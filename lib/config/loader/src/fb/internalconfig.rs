/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */

use std::convert::Infallible;
use std::path::PathBuf;
use std::str::FromStr;

use anyhow::Result;
use configset::config::ConfigSet;
use repo_minimal_info::RepoMinimalInfo;

use crate::fb::mode::FbConfigMode;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Domain {
    Prod,
}

impl Domain {
    pub fn to_str(self) -> &'static str {
        match self {
            Domain::Prod => "prod",
        }
    }
}

impl FromStr for Domain {
    type Err = Infallible;

    fn from_str(_s: &str) -> std::result::Result<Self, Self::Err> {
        Ok(Domain::Prod)
    }
}

pub fn get_domain() -> Domain {
    Domain::Prod
}

pub fn vpnless_config_path() -> PathBuf {
    std::env::temp_dir().join("sapling-vpnless-config")
}

pub struct Generator {
    pub domain: Domain,
}

impl Generator {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        _mode: FbConfigMode,
        _repo_name: Option<impl AsRef<str>>,
        _config_dir: PathBuf,
        _user_name: String,
        _proxy_sock_path: Option<String>,
        _allow_remote_snapshot: bool,
        _info: Option<&RepoMinimalInfo>,
    ) -> Result<Self> {
        Ok(Self {
            domain: get_domain(),
        })
    }

    pub fn execute(&mut self, _canary: Option<String>) -> Result<ConfigSet> {
        Ok(ConfigSet::new().named("internalconfig"))
    }
}
