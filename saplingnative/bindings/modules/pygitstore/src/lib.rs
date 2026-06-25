/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This software may be used and distributed according to the terms of the
 * GNU General Public License version 2.
 */

#![allow(non_camel_case_types)]

use std::sync::Arc;

use ::gitstore::GitStore;
use ::gitstore::ObjectType;
use configmodel::Config;
use cpython::*;
use cpython_ext::PyPath;
use cpython_ext::ResultPyErrExt;
use cpython_ext::convert::ImplInto;
use storemodel::types::HgId as GenericHgId;
use storemodel::types::fetch_mode::FetchMode as GenericFetchMode;
use types::fetch_mode::FetchMode;

mod impl_into;

pub fn init_module(py: Python, package: &str) -> PyResult<PyModule> {
    let name = [package, "gitstore"].join(".");
    let m = PyModule::new(py, &name)?;
    m.add_class::<gitstore>(py)?;
    impl_into::register(py);
    Ok(m)
}

py_class!(pub class gitstore |py| {
    data inner: Arc<GitStore>;

    def __new__(_cls, gitdir: &PyPath, config: ImplInto<Arc<dyn Config>>) -> PyResult<Self> {
        let store = GitStore::open(gitdir.as_path(), &config.into()).map_pyerr_foreign(py)?;
        Self::create_instance(py, Arc::new(store))
    }

    /// readobj(node, kind="any", mode=AllowRemote_bits) -> bytes.
    /// Read a git object of the given type.
    def readobj(&self, node: PyBytes, kind: &str = "any", mode: Option<u16> = None) -> PyResult<PyBytes> {
        let kind = str_to_object_type(py, kind)?;
        let node = py_hgid_to_generic(py, &node)?;
        let mode = py_fetch_mode_to_generic(py, mode)?;
        let data = self.inner(py).read_obj(node, kind, mode).map_pyerr_foreign(py)?;
        Ok(PyBytes::new(py, &data))
    }

    /// readobjsize(node, kind="any") -> int.
    /// Read a git object size without reading its full content.
    def readobjsize(&self, node: PyBytes, kind: &str = "any") -> PyResult<usize> {
        let kind = str_to_object_type(py, kind)?;
        let node = py_hgid_to_generic(py, &node)?;
        let size = self.inner(py).read_obj_size(node, kind).map_pyerr_foreign(py)?;
        Ok(size)
    }

    /// writeobj(kind, data) -> node.
    /// Write object to the store. Not buffered in memory.
    /// Returns the SHA1 hash.
    def writeobj(&self, kind: &str, data: PyBytes) -> PyResult<PyBytes> {
        let kind = str_to_object_type(py, kind)?;
        let node = self
            .inner(py)
            .write_obj(kind, data.data(py))
            .map_pyerr_foreign(py)?;
        Ok(generic_hgid_to_py(py, node))
    }
});

fn py_hgid_to_generic(py: Python, id: &PyBytes) -> PyResult<GenericHgId> {
    GenericHgId::from_slice(id.data(py)).map_pyerr(py)
}

fn generic_hgid_to_py(py: Python, id: GenericHgId) -> PyBytes {
    PyBytes::new(py, id.as_ref())
}

fn py_fetch_mode_to_generic(py: Python, mode: Option<u16>) -> PyResult<GenericFetchMode> {
    let mode = match mode {
        Some(bits) => FetchMode::from_bits(bits).ok_or_else(|| {
            PyErr::new::<exc::ValueError, _>(py, format!("invalid fetch mode bits: {bits}"))
        })?,
        None => FetchMode::AllowRemote,
    };
    Ok(GenericFetchMode::from_bits_truncate(mode.bits()))
}

fn str_to_object_type(py: Python, kind: &str) -> PyResult<ObjectType> {
    match ObjectType::from_str(kind) {
        Some(v) => Ok(v),
        None => Err(PyErr::new::<exc::ValueError, _>(
            py,
            format!("invalid kind: {}", kind),
        )),
    }
}
