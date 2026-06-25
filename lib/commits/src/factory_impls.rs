/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */

//! Register factory constructors.

use std::fs::File;
use std::io::Error;
use std::io::ErrorKind;
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;

use commits_trait::DagCommits;
use edenapi::SaplingRemoteApi;
use storemodel::SerializationFormat;
use storemodel::StoreInfo;

use crate::DoubleWriteCommits;
use crate::HybridCommits;
use crate::OnDiskCommits;
use crate::RevlogCommits;

macro_rules! concat_os_path {
    ($p1:literal, $p2:literal) => {
        // Cannot use std::path::MAIN_SEPARATOR inside concat! yet.
        if cfg!(windows) {
            concat!($p1, '\\', $p2)
        } else {
            concat!($p1, '/', $p2)
        }
    };
}

const HG_COMMITS_PATH: &str = concat_os_path!("hgcommits", "v1");
const LAZY_HASH_PATH: &str = "lazyhashdir";
const SEGMENTS_PATH: &str = concat_os_path!("segments", "v1");

const DOUBLE_WRITE_REQUIREMENT: &str = "doublewritechangelog";
const HYBRID_REQUIREMENT: &str = "hybridchangelog";
const LAZY_TEXT_REQUIREMENT: &str = "lazytextchangelog";
const LAZY_STORE_REQUIREMENT: &str = "lazychangelog";
const SEGMENTS_REQUIREMENT: &str = "segmentedchangelog";
const GIT_FORMAT_REQUIREMENT: &str = "git";
const MAX_PATH_FILE_BYTES: usize = 8 * 1024;

pub(crate) fn setup_commits_constructor() {
    factory::register_constructor("20-hgcommits", maybe_construct_commits);
}

fn get_required_edenapi(info: &dyn StoreInfo) -> anyhow::Result<Arc<dyn SaplingRemoteApi>> {
    match info.remote_peer()? {
        Some(p) => Ok(p),
        None => {
            anyhow::bail!("The commit graph requires a remote peer but the repo does not have one.")
        }
    }
}

fn maybe_construct_commits(
    info: &dyn StoreInfo,
) -> anyhow::Result<Option<Box<dyn DagCommits + Send + 'static>>> {
    let has_invalid_hash = info.has_requirement("invalid-hash");
    let format = match info.has_requirement(GIT_FORMAT_REQUIREMENT) {
        true => SerializationFormat::Git,
        false => SerializationFormat::Hg,
    };

    let Some(store_path) = info.store_path() else {
        return Ok(None);
    };
    if info.has_requirement(LAZY_STORE_REQUIREMENT) {
        let eden_api = get_required_edenapi(info)?;
        tracing::info!(target: "changelog_info", changelog_backend="lazy");
        Ok(Some(open_hybrid(
            store_path,
            eden_api,
            true,
            false,
            format,
            has_invalid_hash,
        )?))
    } else if info.has_requirement(DOUBLE_WRITE_REQUIREMENT) {
        tracing::info!(target: "changelog_info", changelog_backend="doublewrite");
        Ok(Some(open_double(store_path, format)?))
    } else if info.has_requirement(HYBRID_REQUIREMENT) {
        let eden_api = get_required_edenapi(info)?;
        tracing::info!(target: "changelog_info", changelog_backend="hybrid");
        Ok(Some(open_hybrid(
            store_path,
            eden_api,
            false,
            true,
            format,
            has_invalid_hash,
        )?))
    } else if info.has_requirement(LAZY_TEXT_REQUIREMENT) {
        let eden_api = get_required_edenapi(info)?;
        tracing::info!(target: "changelog_info", changelog_backend="lazytext");
        Ok(Some(open_hybrid(
            store_path,
            eden_api,
            false,
            false,
            format,
            has_invalid_hash,
        )?))
    } else if info.has_requirement(SEGMENTS_REQUIREMENT) {
        tracing::info!(target: "changelog_info", changelog_backend="segments");
        Ok(Some(open_segments(store_path, format, has_invalid_hash)?))
    } else {
        tracing::info!(target: "changelog_info", changelog_backend="rustrevlog");
        Ok(Some(Box::new(RevlogCommits::new(store_path, format)?)))
    }
}

fn open_double(
    store_path: &Path,
    format: SerializationFormat,
) -> anyhow::Result<Box<dyn DagCommits + Send + 'static>> {
    let segments_path = calculate_segments_path(store_path);
    let hg_commits_path = store_path.join(HG_COMMITS_PATH);
    let double_commits = DoubleWriteCommits::new(
        store_path,
        segments_path.as_path(),
        hg_commits_path.as_path(),
        format,
    )?;
    Ok(Box::new(double_commits))
}

fn open_hybrid(
    store_path: &Path,
    eden_api: Arc<dyn SaplingRemoteApi>,
    lazy_hash: bool,
    use_revlog: bool,
    format: SerializationFormat,
    has_invalid_commit_hash: bool,
) -> anyhow::Result<Box<dyn DagCommits + Send + 'static>> {
    let segments_path = calculate_segments_path(store_path);
    let hg_commits_path = store_path.join(HG_COMMITS_PATH);
    let lazy_hash_path = get_path_from_file(store_path, LAZY_HASH_PATH);
    let mut hybrid_commits = HybridCommits::new(
        if use_revlog { Some(store_path) } else { None },
        segments_path.as_path(),
        hg_commits_path.as_path(),
        eden_api,
        format,
    )?;
    if let Ok(lazy_path) = lazy_hash_path {
        hybrid_commits.enable_lazy_commit_hashes_from_local_segments(lazy_path.as_path())?;
    } else if lazy_hash {
        hybrid_commits.enable_lazy_commit_hashes();
    }
    let commits = hybrid_commits.with_invalid_commit_hash(has_invalid_commit_hash);
    Ok(Box::new(commits))
}

fn calculate_segments_path(store_path: &Path) -> PathBuf {
    store_path.join(SEGMENTS_PATH)
}

fn get_path_from_file(store_path: &Path, target_file: &str) -> Result<PathBuf, std::io::Error> {
    let path_file = store_path.join(target_file);
    let file = File::open(&path_file)?;
    let mut contents = String::new();
    file.take((MAX_PATH_FILE_BYTES + 1) as u64)
        .read_to_string(&mut contents)?;
    if contents.len() > MAX_PATH_FILE_BYTES {
        return Err(Error::new(
            ErrorKind::InvalidData,
            format!(
                "path indirection file '{}' exceeds maximum size of {} bytes",
                path_file.display(),
                MAX_PATH_FILE_BYTES,
            ),
        ));
    }
    Ok(PathBuf::from(contents))
}

fn open_segments(
    store_path: &Path,
    format: SerializationFormat,
    has_invalid_commit_hash: bool,
) -> anyhow::Result<Box<dyn DagCommits + Send + 'static>> {
    let commits = OnDiskCommits::new(
        &calculate_segments_path(store_path),
        &store_path.join(HG_COMMITS_PATH),
        format,
    )?;
    let commits = commits.with_invalid_commit_hash(has_invalid_commit_hash);
    Ok(Box::new(commits))
}
