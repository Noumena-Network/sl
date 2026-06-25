/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */

use std::path::Path;

use anyhow::Result;
pub fn get_remote_configs<C>(
    _is_pub: bool,
    _use_service_user: bool,
    _remote_url: Option<String>,
    _limit_seconds: u64,
    _http_config: http_client::Config,
    _cache_path: &Path,
    _remote_config_snapshot: Option<&str>,
    _config_hash_index: &str,
    _config_up_to_date_index: &str,
    _config_index: &str,
) -> Result<C> {
    Err(anyhow::anyhow!(
        "remote config loading is not available in this build"
    ))
}

pub fn maybe_set_http_cat_header() {}

pub fn read_local_config<C>(_cache_path: &Path) -> Option<C> {
    None
}

pub fn should_fetch_configs(_limit_seconds: u64, _cache_path: &Path) -> bool {
    false
}
