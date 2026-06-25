/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This software may be used and distributed according to the terms of the
 * GNU General Public License version 2.
 */

use types::Id20;
use types::Key;
use types::RepoPathBuf;

/// `types::Key` but in the compact form.
/// Accepts `(path, node)` format from Python, instead of the more verbose
/// `{'path': path, 'node': node}`.
pub struct CompactKey(RepoPathBuf, Id20);

impl CompactKey {
    pub(crate) fn new(path: RepoPathBuf, hgid: Id20) -> Self {
        Self(path, hgid)
    }

    pub(crate) fn into_key(self) -> Key {
        Key::new(self.0, self.1)
    }

    pub(crate) fn from_key(key: Key) -> CompactKey {
        Self(key.path, key.hgid)
    }

    pub(crate) fn path(&self) -> &RepoPathBuf {
        &self.0
    }

    pub(crate) fn hgid(&self) -> &Id20 {
        &self.1
    }
}
