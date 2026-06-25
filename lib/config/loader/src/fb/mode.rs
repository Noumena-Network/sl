/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */

use std::path::PathBuf;
use std::str::FromStr;

use anyhow::anyhow;
use identity::Identity;

#[derive(Clone, Debug)]
pub enum FbConfigMode {
    Full,
    Disabled,
    OfflineJsonOverride(PathBuf),
}

impl FbConfigMode {
    pub fn from_identity(_identity: &Identity) -> Self {
        Self::Full
    }

    pub fn need_dynamic_generator(&self) -> bool {
        !matches!(self, Self::Disabled)
    }

    pub fn need_static(&self) -> bool {
        matches!(self, Self::Full | Self::OfflineJsonOverride(_))
    }
}

impl Default for FbConfigMode {
    fn default() -> Self {
        Self::Full
    }
}

impl FromStr for FbConfigMode {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let value = value.trim();
        if value.is_empty() || value.eq_ignore_ascii_case("full") {
            return Ok(Self::Full);
        }
        if value.eq_ignore_ascii_case("disabled")
            || value.eq_ignore_ascii_case("disable")
            || value.eq_ignore_ascii_case("off")
            || value.eq_ignore_ascii_case("none")
        {
            return Ok(Self::Disabled);
        }
        if let Some(path) = value.strip_prefix("offline:") {
            let path = path.trim();
            if path.is_empty() {
                return Err(anyhow!("offline mode requires a cache path"));
            }
            return Ok(Self::OfflineJsonOverride(PathBuf::from(path)));
        }
        Ok(Self::OfflineJsonOverride(PathBuf::from(value)))
    }
}
