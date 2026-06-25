/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */

pub mod constants;
pub mod requirements;

use std::io::Read;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Result;
use anyhow::bail;
use fs_err as fs;
use identity::dotgit::follow_dotgit_path;
pub use requirements::Requirements;

const MAX_SHAREDPATH_BYTES: u64 = 1024 * 1024;

/// RepoMinimalInfo contains:
/// - Identity.
/// - Shared path and shared identity.
/// - Repo requirements.
///
/// It can be useful by the config loader to decide extra config
/// per requirement.
#[derive(Clone)]
pub struct RepoMinimalInfo {
    pub path: PathBuf,
    pub ident: identity::Identity,
    pub shared_path: PathBuf,
    pub shared_ident: identity::Identity,
    pub store_path: PathBuf,
    pub dot_hg_path: PathBuf,
    pub shared_dot_hg_path: PathBuf,
    pub requirements: Requirements,
    pub store_requirements: Requirements,
}

impl RepoMinimalInfo {
    /// Load the minimal info from a given path.
    ///
    /// If there is no supported repo at the given path, return `None`.
    /// Does not look at ancestor directories.
    pub fn from_repo_root(mut path: PathBuf) -> Result<Self> {
        if !path.is_absolute() {
            path = fs::canonicalize(path)?;
        }
        let ident = match identity::sniff_dir(&path)? {
            Some(ident) => ident,
            None => bail!("repository {} not found!", path.display()),
        };

        let (dot_git_path, dot_hg_path) = if ident.is_dot_git() {
            let dot_git_path = follow_dotgit_path(path.join(".git"));
            let dot_dir = "sl";
            let dot_sl_path = dot_git_path.join(dot_dir);
            (Some(dot_git_path), dot_sl_path)
        } else {
            (None, path.join(ident.dot_dir()))
        };
        let (shared_dot_hg_path, shared_path, shared_ident) =
            match (read_sharedpath(&dot_hg_path)?, dot_git_path) {
                (Some((path, ident)), _) => (path.join(ident.dot_dir()), path, ident),
                (None, None) => (path.join(ident.dot_dir()), path.clone(), ident),
                (None, Some(_dot_git_path)) => (dot_hg_path.clone(), path.clone(), ident),
            };
        let store_path = shared_dot_hg_path.join("store");
        let requirements = Requirements::load_repo_requirements(&dot_hg_path)?;
        let store_requirements = Requirements::load_store_requirements(&store_path)?;

        let info = Self {
            path,
            ident,
            shared_path,
            shared_ident,
            store_path,
            dot_hg_path,
            shared_dot_hg_path,
            requirements,
            store_requirements,
        };

        Ok(info)
    }
}

fn load_sharedpath_parent(dot_path: &Path) -> Option<PathBuf> {
    let mut file = fs::File::open(dot_path.join("sharedpath")).ok()?;
    let mut sharedpath = String::new();
    let bytes_read = file
        .take(MAX_SHAREDPATH_BYTES + 1)
        .read_to_string(&mut sharedpath)
        .ok()?;
    if (bytes_read as u64) > MAX_SHAREDPATH_BYTES {
        return None;
    }
    let sharedpath = PathBuf::from(sharedpath);
    Some(PathBuf::from(sharedpath.parent()?))
}

pub fn read_sharedpath(dot_path: &Path) -> Result<Option<(PathBuf, identity::Identity)>> {
    let sharedpath = load_sharedpath_parent(dot_path);

    if let Some(mut possible_path) = sharedpath {
        // sharedpath can be relative to our dot dir.
        possible_path = dot_path.join(possible_path);

        return match identity::sniff_dir(&possible_path)? {
            Some(ident) => Ok(Some((possible_path, ident))),
            None => bail!(
                "sharedpath points to nonexistent directory {}!",
                possible_path.display()
            ),
        };
    }

    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::MAX_SHAREDPATH_BYTES;
    use super::load_sharedpath_parent;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "repo_minimal_info_{}_{}_{}",
            name,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system time")
                .as_nanos(),
        ))
    }

    #[test]
    fn load_sharedpath_parent_accepts_valid_file() {
        let dir = temp_dir("valid");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("sharedpath"), "../shared/.hg\n").unwrap();

        let sharedpath = load_sharedpath_parent(&dir).unwrap();

        assert_eq!(sharedpath, std::path::PathBuf::from("../shared"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_sharedpath_parent_returns_none_for_oversized_file() {
        let dir = temp_dir("oversized");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("sharedpath"),
            vec![b'a'; (MAX_SHAREDPATH_BYTES + 1) as usize],
        )
        .unwrap();

        assert!(load_sharedpath_parent(&dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
