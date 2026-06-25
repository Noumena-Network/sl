/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This software may be used and distributed according to the terms of the
 * GNU General Public License version 2.
 */

use std::collections::BTreeMap;
use std::sync::Arc;

use cpython::*;
use cpython_ext::PyNone;
use cpython_ext::ResultPyErrExt;
use cpython_ext::convert::Serde;
use pyconfigloader::config as PyConfig;
use types::HgId;
use types::RepoPathBuf;
use types::workingcopy_client::CheckoutConflict;
use types::workingcopy_client::CheckoutMode;
use types::workingcopy_client::ConflictType;
use types::workingcopy_client::FileStatus;
use types_generic::HgId as GenericHgId;
use types_generic::RepoPathBuf as GenericRepoPathBuf;
use types_generic::workingcopy_client::CheckoutConflict as GenericCheckoutConflict;
use types_generic::workingcopy_client::CheckoutMode as GenericCheckoutMode;
use types_generic::workingcopy_client::ConflictType as GenericConflictType;
use types_generic::workingcopy_client::FileStatus as GenericFileStatus;
use ::types as types_generic;

pub fn init_module(py: Python, package: &str) -> PyResult<PyModule> {
    let name = [package, "workingcopyclient"].join(".");
    let m = PyModule::new(py, &name)?;
    m.add_class::<WorkingCopyClient>(py)?;
    #[cfg(feature = "eden")]
    feature_eden::populate_module(py, &m)?;
    Ok(m)
}

fn hgid_to_generic(hgid: HgId) -> GenericHgId {
    GenericHgId::from_byte_array(hgid.into_byte_array())
}

fn repo_path_buf_from_generic(path: &GenericRepoPathBuf) -> RepoPathBuf {
    RepoPathBuf::from_string(path.to_string())
        .expect("generic RepoPathBuf must satisfy sapling-py RepoPathBuf invariants")
}

fn file_status_from_generic(status: GenericFileStatus) -> FileStatus {
    match status {
        GenericFileStatus::Added => FileStatus::Added,
        GenericFileStatus::Modified => FileStatus::Modified,
        GenericFileStatus::Removed => FileStatus::Removed,
        GenericFileStatus::Ignored => FileStatus::Ignored,
    }
}

fn checkout_mode_to_generic(mode: CheckoutMode) -> GenericCheckoutMode {
    match mode {
        CheckoutMode::Normal => GenericCheckoutMode::Normal,
        CheckoutMode::Force => GenericCheckoutMode::Force,
        CheckoutMode::DryRun => GenericCheckoutMode::DryRun,
    }
}

fn conflict_type_from_generic(conflict_type: GenericConflictType) -> ConflictType {
    match conflict_type {
        GenericConflictType::Error => ConflictType::Error,
        GenericConflictType::ModifiedRemoved => ConflictType::ModifiedRemoved,
        GenericConflictType::UntrackedAdded => ConflictType::UntrackedAdded,
        GenericConflictType::RemovedModified => ConflictType::RemovedModified,
        GenericConflictType::MissingRemoved => ConflictType::MissingRemoved,
        GenericConflictType::ModifiedModified => ConflictType::ModifiedModified,
        GenericConflictType::DirectoryNotEmpty => ConflictType::DirectoryNotEmpty,
    }
}

fn checkout_conflict_from_generic(conflict: GenericCheckoutConflict) -> CheckoutConflict {
    CheckoutConflict {
        path: repo_path_buf_from_generic(&conflict.path),
        conflict_type: conflict_type_from_generic(conflict.conflict_type),
        message: conflict.message,
    }
}

py_class!(pub class WorkingCopyClient |py| {
    data inner: Arc<dyn workingcopy::client::WorkingCopyClient>;

    /// get_status(commit, list_ignored=False) -> {path: 'A' | 'M' | 'R' | 'I'}
    def get_status(&self, commit: Serde<HgId>, list_ignored: bool = false) -> PyResult<Serde<BTreeMap<RepoPathBuf, FileStatus>>> {
        let inner = self.inner(py);
        let result = py
            .allow_threads(|| inner.get_status(hgid_to_generic(commit.0), list_ignored))
            .map_pyerr(py)?;
        Ok(Serde(
            result
                .into_iter()
                .map(|(path, status)| (repo_path_buf_from_generic(&path), file_status_from_generic(status)))
                .collect(),
        ))
    }

    /// set_parents(p1, p2, p1_tree) -> None
    def set_parents(&self, p1: Serde<HgId>, p2: Serde<Option<HgId>>, p1_tree: Serde<HgId>) -> PyResult<PyNone> {
        let inner = self.inner(py);
        py.allow_threads(|| {
            inner.set_parents(
                hgid_to_generic(p1.0),
                p2.0.map(hgid_to_generic),
                hgid_to_generic(p1_tree.0),
            )
        }).map_pyerr(py)?;
        Ok(PyNone)
    }

    /// checkout(config, node, tree_node, mode: 'NORMAL' | 'FORCE' | 'DRY_RUN')
    ///   -> [{'path': str, 'conflict_type': 'ERROR' | 'MODIFIED_REMOVED' | ..., 'message': str}]
    /// All conflict types: "ERROR", "MODIFIED_REMOVED", "UNTRACKED_ADDED", "REMOVED_MODIFIED",
    /// "MISSING_REMOVED", "MODIFIED_MODIFIED", "DIRECTORY_NOT_EMPTY".
    def checkout(&self, config: PyConfig, node: Serde<HgId>, tree_node: Serde<HgId>, mode: Serde<CheckoutMode>) -> PyResult<Serde<Vec<CheckoutConflict>>> {
        let inner = self.inner(py);
        let config = &config.get_cfg(py);
        let result = py
            .allow_threads(|| {
                inner.checkout(
                    config,
                    hgid_to_generic(node.0),
                    hgid_to_generic(tree_node.0),
                    checkout_mode_to_generic(mode.0),
                )
            })
            .map_pyerr(py)?;
        Ok(Serde(
            result
                .into_iter()
                .map(checkout_conflict_from_generic)
                .collect(),
        ))
    }
});

#[cfg(feature = "eden")]
pub mod feature_eden;
