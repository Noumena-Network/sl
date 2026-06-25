/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This software may be used and distributed according to the terms of the
 * GNU General Public License version 2.
 */

#![allow(non_camel_case_types)]

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::Path;
use std::str::FromStr;
use std::sync::Arc;

use ::metalog as metalog_generic;
use ::metalog::CommitOptions;
use ::metalog::Id20;
use ::metalog::MetaLog;
use ::metalog::Phase;
use ::metalog::RefName;
use ::metalog::Repair;
use ::metalog::constants::*;
use cpython::*;
use cpython_ext::Bytes;
use cpython_ext::PyNone;
use cpython_ext::PyPath;
use cpython_ext::PyPathBuf;
use cpython_ext::ResultPyErrExt;
use cpython_ext::error::Error as CpythonError;
use cpython_ext::error::Result as CpythonResult;
use parking_lot::RwLock;

fn into_cpython_result<T, E>(result: Result<T, E>) -> CpythonResult<T>
where
    E: std::fmt::Display,
{
    result.map_err(|err| CpythonError::msg(format!("{err:#}")))
}

pub fn init_module(py: Python, package: &str) -> PyResult<PyModule> {
    let name = [package, "metalog"].join(".");
    let m = PyModule::new(py, &name)?;
    m.add_class::<metalog>(py)?;
    m.add(py, "tracked", py_fn!(py, tracked()))?;
    Ok(m)
}

py_class!(pub class metalog |py| {
    data log: Arc<RwLock<MetaLog>>;
    data fspath: String;

    def __new__(_cls, path: String, root: Option<Bytes> = None) -> PyResult<Self> {
        let root = root.and_then(|s| Id20::from_slice(s.as_ref()).ok());
        let log = MetaLog::open(&path, root).map_pyerr_foreign(py)?;
        Self::create_instance(py, Arc::new(RwLock::new(log)), path)
    }

    /// Initializes a new metalog at the given path. It obtains the root id from
    /// certain environment variables if they are set.
    @staticmethod
    def openfromenv(path: String) -> PyResult<Self> {
        let log = MetaLog::open_from_env(Path::new(path.as_str())).map_pyerr_foreign(py)?;
        Self::create_instance(py, Arc::new(RwLock::new(log)), path)
    }

    /// List all roots.
    def roots(&self) -> PyResult<Vec<Bytes>> {
        let path = self.fspath(py);
        let root_ids = MetaLog::list_roots(path).map_pyerr_foreign(py)?;
        Ok(root_ids.into_iter().map(|id| Bytes::from(id.as_ref().to_vec())).collect())
    }

    /// Check out a "root".
    def checkout(&self, root: Bytes) -> PyResult<Self> {
        let root = Id20::from_slice(root.as_ref()).map_pyerr_foreign(py)?;
        let log = self.log(py).read().checkout(root).map_pyerr_foreign(py)?;
        let path = self.fspath(py);
        Self::create_instance(py, Arc::new(RwLock::new(log)), path.clone())
    }

    /// Compact the metalog at the given path by only keeping the last entry.
    /// Reduce filesystem usage.
    @staticmethod
    def compact(path: String) -> PyResult<PyNone> {
        MetaLog::compact(path).map_pyerr_foreign(py)?;
        Ok(PyNone)
    }

    @staticmethod
    def listroots(path: String) -> PyResult<Vec<Bytes>> {
        let root_ids = MetaLog::list_roots(path).map_pyerr_foreign(py)?;
        Ok(root_ids.into_iter().map(|id| Bytes::from(id.as_ref().to_vec())).collect())
    }

    /// Lookup an item by key. Return None if the key does not exist.
    def get(&self, key: &str) -> PyResult<Option<PyBytes>> {
        let log = self.log(py).read();
        let data = log.get(key).map_pyerr_foreign(py)?;
        Ok(data.map(|data| PyBytes::new(py, &data)))
    }

    /// Get (binary) content hash of the key, or None if the key does not exist.
    def get_hash(&self, key: &str) -> PyResult<Option<PyBytes>> {
        let log = self.log(py).read();
        let data = log.get_hash(key);
        Ok(data.map(|data| PyBytes::new(py, data.as_ref())))
    }

    /// Set an item. Return the Id of value.
    def set(&self, key: &str, value: Bytes) -> PyResult<Bytes> {
        let mut log = self.log(py).write();
        let id = log.set(key, value.as_ref()).map_pyerr_foreign(py)?;
        Ok(Bytes::from(id.as_ref().to_vec()))
    }

    /// Remove an item. Does not raise if the key does not exist.
    def remove(&self, key: &str) -> PyResult<PyNone> {
        let mut log = self.log(py).write();
        log.remove(key).map_pyerr_foreign(py)?;
        Ok(PyNone)
    }

    /// Get all keys.
    def keys(&self) -> PyResult<Vec<Bytes>> {
        let keys = self.log(py).read()
            .keys().iter().map(|s| Bytes::from(s.as_bytes().to_vec())).collect();
        Ok(keys)
    }

    /// Write pending data to disk. Raise if race condition is detected.
    def commit(&self, message: &str, _time: Option<u64> = None, pending: bool = false) -> PyResult<Bytes> {
        let mut opts = CommitOptions::default();
        opts.detached = pending;
        opts.message = message;
        let id = self.log(py).write().commit(opts).map_pyerr_foreign(py)?;
        Ok(Bytes::from(id.as_ref().to_vec()))
    }

    /// Export to a git repository
    def exportgit(&self, path: String) -> PyResult<PyNone> {
        let log = self.log(py).read();
        log.export_git(Path::new(&path)).map_pyerr_foreign(py)?;
        Ok(PyNone)
    }

    /// Test if there are uncommitted changes.
    def isdirty(&self) -> PyResult<bool> {
        Ok(self.log(py).read().is_dirty())
    }

    /// Why the change was made.
    def message(&self) -> PyResult<String> {
        Ok(self.log(py).read().message().to_string())
    }

    /// When the change was made.
    def timestamp(&self) -> PyResult<u64> {
        Ok(self.log(py).read().timestamp())
    }

    /// The root id.
    def root(&self) -> PyResult<PyBytes> {
        Ok(PyBytes::new(py, self.log(py).read().root_id().as_ref()))
    }

    /// Path on the filesystem.
    def path(&self) -> PyResult<PyPathBuf> {
        Ok(PyPath::from_str(self.fspath(py)).to_owned())
    }

    def __getitem__(&self, key: String) -> PyResult<Option<PyBytes>> {
        self.get(py, &key)
    }

    def __setitem__(&self, key: String, value: Bytes) -> PyResult<()> {
        self.set(py, &key, value)?;
        Ok(())
    }

    def __delitem__(&self, key: String) -> PyResult<()> {
        self.remove(py, &key)?;
        Ok(())
    }

    @staticmethod
    def repair(path: &str) -> PyResult<String> {
        py.allow_threads(|| MetaLog::repair(path)).map_pyerr_foreign(py)
    }

    // metalog_ext APIs

    def get_bookmarks(&self) -> PyResult<PyDict> {
        let log = self.log(py).read();
        let decoded = log.get_bookmarks().map_pyerr_foreign(py)?;
        decode_name_ids(py, decoded)
    }

    def get_git_refs(&self) -> PyResult<PyDict> {
        let log = self.log(py).read();
        let decoded = log.get_git_refs().map_pyerr_foreign(py)?;
        decode_name_ids(py, decoded)
    }

    def get_remotenames(&self) -> PyResult<PyDict> {
        let log = self.log(py).read();
        let decoded = log.get_remotenames().map_pyerr_foreign(py)?;
        decode_name_ids(py, decoded)
    }

    def get_remotename_phases(&self) -> PyResult<PyDict> {
        let log = self.log(py).read();
        let decoded = log.get_remotename_phases().map_pyerr_foreign(py)?;
        decode_name_phases(py, decoded)
    }

    def get_visibleheads(&self) -> PyResult<PyList> {
        let log = self.log(py).read();
        let decoded = log.get_visibleheads().map_pyerr_foreign(py)?;
        decode_ids(py, decoded)
    }

    def set_bookmarks(&self, value: PyDict) -> PyResult<PyNone> {
        let mut log = self.log(py).write();
        log.set_bookmarks(&extract_name_ids(py, value)?)
            .map_pyerr_foreign(py)?;
        Ok(PyNone)
    }

    def set_git_refs(&self, value: PyDict) -> PyResult<PyNone> {
        let mut log = self.log(py).write();
        log.set_git_refs(&extract_name_ids(py, value)?)
            .map_pyerr_foreign(py)?;
        Ok(PyNone)
    }

    def set_remotenames(&self, value: PyDict) -> PyResult<PyNone> {
        let mut log = self.log(py).write();
        log.set_remotenames(&extract_name_ids(py, value)?)
            .map_pyerr_foreign(py)?;
        Ok(PyNone)
    }

    def set_remotename_phases(&self, value: PyDict) -> PyResult<PyNone> {
        let mut log = self.log(py).write();
        log.set_remotename_phases(&extract_name_phases(py, value)?)
            .map_pyerr_foreign(py)?;
        Ok(PyNone)
    }

    def set_visibleheads(&self, value: PyList) -> PyResult<PyNone> {
        let mut log = self.log(py).write();
        log.set_visibleheads(&extract_ids(py, value)?)
            .map_pyerr_foreign(py)?;
        Ok(PyNone)
    }
});

impl self::metalog {
    pub fn metalog_rwlock(&self, py: Python) -> Arc<RwLock<MetaLog>> {
        self.log(py).clone()
    }

    pub fn from_generic_rwlock(
        py: Python,
        log: Arc<RwLock<metalog_generic::MetaLog>>,
        path: String,
    ) -> PyResult<Self> {
        let generic = log.read();
        let root = Id20::from_slice(generic.root_id().as_ref()).map_pyerr_foreign(py)?;
        let mut sapling = MetaLog::open(&path, Some(root)).map_pyerr_foreign(py)?;

        let generic_keys: BTreeSet<String> =
            generic.keys().into_iter().map(str::to_owned).collect();
        let sapling_keys: Vec<String> = sapling.keys().into_iter().map(str::to_owned).collect();

        for key in sapling_keys {
            if !generic_keys.contains(&key) {
                sapling.remove(&key).map_pyerr_foreign(py)?;
            }
        }

        for key in &generic_keys {
            if let Some(value) = generic.get(key).map_pyerr_foreign(py)? {
                sapling.set(key, value.as_ref()).map_pyerr_foreign(py)?;
            }
        }

        let bookmarks = bookmark_map_from_generic(&generic.get_bookmarks().map_pyerr_foreign(py)?)
            .map_pyerr_foreign(py)?;
        let git_refs = bookmark_map_from_generic(&generic.get_git_refs().map_pyerr_foreign(py)?)
            .map_pyerr_foreign(py)?;
        let remotenames =
            bookmark_map_from_generic(&generic.get_remotenames().map_pyerr_foreign(py)?)
                .map_pyerr_foreign(py)?;
        let remotename_phases =
            phase_map_from_generic(&generic.get_remotename_phases().map_pyerr_foreign(py)?)
                .map_pyerr_foreign(py)?;
        let visibleheads = id_list_from_generic(&generic.get_visibleheads().map_pyerr_foreign(py)?)
            .map_pyerr_foreign(py)?;

        sapling.set_bookmarks(&bookmarks).map_pyerr_foreign(py)?;
        sapling.set_git_refs(&git_refs).map_pyerr_foreign(py)?;
        sapling
            .set_remotenames(&remotenames)
            .map_pyerr_foreign(py)?;
        sapling
            .set_remotename_phases(&remotename_phases)
            .map_pyerr_foreign(py)?;
        sapling
            .set_visibleheads(&visibleheads)
            .map_pyerr_foreign(py)?;

        Self::create_instance(py, Arc::new(RwLock::new(sapling)), path)
    }

    pub fn to_generic_snapshot(&self, py: Python) -> CpythonResult<metalog_generic::MetaLog> {
        let path = self.fspath(py).clone();
        let sapling_log = self.log(py).read();
        let root = metalog_generic::Id20::from_slice(sapling_log.root_id().as_ref())?;
        let mut generic = metalog_generic::MetaLog::open(&path, Some(root))?;
        let bookmarks =
            bookmark_map_to_generic(&into_cpython_result(sapling_log.get_bookmarks())?)?;
        let git_refs = bookmark_map_to_generic(&into_cpython_result(sapling_log.get_git_refs())?)?;
        let remotenames =
            bookmark_map_to_generic(&into_cpython_result(sapling_log.get_remotenames())?)?;
        let visibleheads =
            id_list_to_generic(&into_cpython_result(sapling_log.get_visibleheads())?)?;
        into_cpython_result(generic.set_bookmarks(&bookmarks))?;
        into_cpython_result(generic.set_git_refs(&git_refs))?;
        into_cpython_result(generic.set_remotenames(&remotenames))?;
        into_cpython_result(generic.set_visibleheads(&visibleheads))?;
        Ok(generic)
    }

    pub fn reload_from_generic(
        &self,
        py: Python,
        generic: &metalog_generic::MetaLog,
    ) -> CpythonResult<()> {
        let mut sapling = self.log(py).write();
        let bookmarks = bookmark_map_from_generic(&into_cpython_result(generic.get_bookmarks())?)?;
        let git_refs = bookmark_map_from_generic(&into_cpython_result(generic.get_git_refs())?)?;
        let remotenames =
            bookmark_map_from_generic(&into_cpython_result(generic.get_remotenames())?)?;
        let remotename_phases =
            phase_map_from_generic(&into_cpython_result(generic.get_remotename_phases())?)?;
        let visibleheads = id_list_from_generic(&into_cpython_result(generic.get_visibleheads())?)?;
        into_cpython_result(sapling.set_bookmarks(&bookmarks))?;
        into_cpython_result(sapling.set_git_refs(&git_refs))?;
        into_cpython_result(sapling.set_remotenames(&remotenames))?;
        into_cpython_result(sapling.set_remotename_phases(&remotename_phases))?;
        into_cpython_result(sapling.set_visibleheads(&visibleheads))?;
        Ok(())
    }
}

fn bookmark_map_to_generic(
    map: &BTreeMap<RefName, Id20>,
) -> CpythonResult<BTreeMap<metalog_generic::RefName, metalog_generic::Id20>> {
    map.iter()
        .map(|(name, id)| {
            Ok((
                metalog_generic::RefName::try_from(name.to_string())?,
                metalog_generic::Id20::from_slice(id.as_ref())?,
            ))
        })
        .collect()
}

fn id_list_to_generic(ids: &[Id20]) -> CpythonResult<Vec<metalog_generic::Id20>> {
    ids.iter()
        .map(|id| Ok(metalog_generic::Id20::from_slice(id.as_ref())?))
        .collect()
}

fn bookmark_map_from_generic(
    map: &BTreeMap<metalog_generic::RefName, metalog_generic::Id20>,
) -> CpythonResult<BTreeMap<RefName, Id20>> {
    map.iter()
        .map(|(name, id)| {
            Ok((
                RefName::try_from(name.to_string())?,
                Id20::from_slice(id.as_ref())?,
            ))
        })
        .collect()
}

fn phase_map_from_generic(
    map: &BTreeMap<metalog_generic::RefName, metalog_generic::Phase>,
) -> CpythonResult<BTreeMap<RefName, Phase>> {
    map.iter()
        .map(|(name, phase)| {
            let phase = match phase {
                metalog_generic::Phase::Public => Phase::Public,
                metalog_generic::Phase::Draft => Phase::Draft,
            };
            Ok((RefName::try_from(name.to_string())?, phase))
        })
        .collect()
}

fn id_list_from_generic(ids: &[metalog_generic::Id20]) -> CpythonResult<Vec<Id20>> {
    ids.iter()
        .map(|id| Ok(Id20::from_slice(id.as_ref())?))
        .collect()
}

fn decode_name_ids(py: Python, decoded: BTreeMap<RefName, Id20>) -> PyResult<PyDict> {
    let dict = PyDict::new(py);
    for (name, id) in decoded {
        dict.set_item(py, name.to_string(), PyBytes::new(py, id.as_ref()))?;
    }
    Ok(dict)
}

fn extract_name_ids(py: Python, value: PyDict) -> PyResult<BTreeMap<RefName, Id20>> {
    let mut decoded = BTreeMap::new();
    for item in value.items(py).iter() {
        let name = item.0.extract::<String>(py)?;
        let id = item.1.extract::<PyBytes>(py)?;
        decoded.insert(
            RefName::try_from(name).map_pyerr(py)?,
            Id20::from_slice(id.data(py)).map_pyerr(py)?,
        );
    }
    Ok(decoded)
}

fn decode_name_phases(py: Python, decoded: BTreeMap<RefName, Phase>) -> PyResult<PyDict> {
    let dict = PyDict::new(py);
    for (name, phase) in decoded {
        dict.set_item(py, name.to_string(), phase.to_string())?;
    }
    Ok(dict)
}

fn extract_name_phases(py: Python, value: PyDict) -> PyResult<BTreeMap<RefName, Phase>> {
    let mut decoded = BTreeMap::new();
    for item in value.items(py).iter() {
        let name = item.0.extract::<String>(py)?;
        let phase = item.1.extract::<String>(py)?;
        decoded.insert(
            RefName::try_from(name).map_pyerr(py)?,
            Phase::from_str(&phase).map_err(|err| PyErr::new::<exc::ValueError, _>(py, err))?,
        );
    }
    Ok(decoded)
}

fn decode_ids(py: Python, ids: Vec<Id20>) -> PyResult<PyList> {
    let ids = ids
        .into_iter()
        .map(|id| PyBytes::new(py, id.as_ref()).into_object())
        .collect::<Vec<_>>();
    Ok(PyList::new(py, &ids))
}

fn extract_ids(py: Python, ids: PyList) -> PyResult<Vec<Id20>> {
    ids.iter(py)
        .map(|id| {
            let id = id.extract::<PyBytes>(py)?;
            Id20::from_slice(id.data(py)).map_pyerr(py)
        })
        .collect()
}

fn tracked(_py: Python) -> PyResult<Vec<String>> {
    Ok(METALOG_TRACKED
        .into_iter()
        .map(|key| key.to_string())
        .collect())
}
