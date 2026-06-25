/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */

use std::path::Path;
use std::path::PathBuf;

pub fn remote_cache_path(config_dir: &Path) -> PathBuf {
    config_dir.join("hgrc.remote_cache")
}

pub fn config_url() -> Option<String> {
    None
}

pub fn fetch_canary_config() -> Option<String> {
    None
}

pub fn get_http_config() -> Option<String> {
    None
}
