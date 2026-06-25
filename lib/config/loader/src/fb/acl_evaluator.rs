/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */

//! Internal ACL evaluator hooks for config loading.
//!
//! The open-source layout does not currently wire any callsites to this module.
//! Keep a concrete implementation surface here so internal callsites can be
//! restored incrementally without further module-structure changes.

#[derive(Clone, Debug, Default)]
pub(crate) struct AclEvaluator;

impl AclEvaluator {
    pub(crate) fn new() -> Self {
        Self
    }
}
