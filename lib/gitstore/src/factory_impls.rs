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

use anyhow::Context;
use storemodel::Result as StoreModelResult;
use storemodel::StoreInfo;
use storemodel::StoreOutput;

use crate::GitStore;

const MAX_PATH_FILE_BYTES: usize = 8 * 1024;

fn into_storemodel_anyhow<T, E: std::fmt::Display>(
    result: std::result::Result<T, E>,
) -> StoreModelResult<T> {
    result.map_err(|err| storemodel::anyhow::Error::msg(format!("{err:#}")))
}

fn read_path_from_file(path: &Path) -> Result<PathBuf, Error> {
    let file = File::open(path)?;
    let mut contents = String::new();
    file.take((MAX_PATH_FILE_BYTES + 1) as u64)
        .read_to_string(&mut contents)?;
    if contents.len() > MAX_PATH_FILE_BYTES {
        return Err(Error::new(
            ErrorKind::InvalidData,
            format!(
                "path indirection file '{}' exceeds maximum size of {} bytes",
                path.display(),
                MAX_PATH_FILE_BYTES,
            ),
        ));
    }
    Ok(PathBuf::from(contents))
}

pub(crate) fn setup_git_store_constructor() {
    fn maybe_construct_git_store(
        info: &dyn StoreInfo,
    ) -> StoreModelResult<Option<Box<dyn StoreOutput>>> {
        if info.has_requirement("git-store") {
            const GIT_DIR_FILE: &str = "gitdir";
            let store_path = match info.store_path() {
                Some(p) => p,
                None => return Ok(None),
            };
            let git_dir = store_path.join(into_storemodel_anyhow(read_path_from_file(
                &store_path.join(GIT_DIR_FILE),
            ))?);
            let store = into_storemodel_anyhow(
                GitStore::open(&git_dir, info.config()).context("opening git store"),
            )?;
            let store = Arc::new(store);
            Ok(Some(Box::new(store) as Box<dyn StoreOutput>))
        } else {
            Ok(None)
        }
    }
    factory::register_constructor("git", maybe_construct_git_store);
}
