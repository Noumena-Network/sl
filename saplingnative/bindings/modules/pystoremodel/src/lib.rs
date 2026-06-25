/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This software may be used and distributed according to the terms of the
 * GNU General Public License version 2.
 */

use std::sync::Arc;

use cpython::*;
use cpython_ext::PyIter;
use cpython_ext::PyNone;
use cpython_ext::PyPathBuf;
use cpython_ext::ResultPyErrExt;
use cpython_ext::convert::ImplInto;
use cpython_ext::error::Error as PyAnyhowError;
use cpython_ext::error::Result as PyAnyhowResult;
use storemodel::Bytes;
use storemodel::FileStore as NativeFileStore;
use storemodel::InsertOpts;
use storemodel::KeyStore as NativeKeyStore;
use storemodel::Kind;
use storemodel::SerializationFormat;
use storemodel::TreeEntry as NativeTreeEntry;
use storemodel::TreeItemFlag;
use storemodel::TreeStore as NativeTreeStore;
use types::FetchContext;
use types::HgId;
use types::Id20;
use types::PathComponent;
use types::PathComponentBuf;
use types::RepoPath;
use types::fetch_mode::FetchMode;
use types::tree::FileType;

mod key;
use key::CompactKey;

fn into_local_anyhow<T, E: std::fmt::Display>(result: Result<T, E>) -> PyAnyhowResult<T> {
    result.map_err(|err| PyAnyhowError::msg(format!("{err:#}")))
}

fn into_local_anyhow_iter<I, T, E>(iter: I) -> impl Iterator<Item = PyAnyhowResult<T>>
where
    I: Iterator<Item = Result<T, E>>,
    E: std::fmt::Display,
{
    iter.map(into_local_anyhow)
}

pub fn init_module(py: Python, package: &str) -> PyResult<PyModule> {
    let name = [package, "storemodel"].join(".");

    let m = PyModule::new(py, &name)?;
    m.add_class::<FileStore>(py)?;
    m.add_class::<KeyStore>(py)?;
    m.add_class::<TreeEntry>(py)?;
    m.add_class::<TreeStore>(py)?;
    m.add(
        py,
        "deserialize_tree",
        py_fn!(py, deserialize_tree(data: PyBytes, format: PyObject)),
    )?;
    m.add(
        py,
        "serialize_tree",
        py_fn!(py, serialize_tree(items: PyList, format: PyObject)),
    )?;

    Ok(m)
}

py_class!(pub class KeyStore |py| {
    data inner: Arc<dyn NativeKeyStore>;

    /// get_content_iter(keys, fetch_mode = (AllowRemote)) -> Iterator[Tuple[Key, bytes]]
    def get_content_iter(&self, keys: PyList, fetch_mode: Option<u16> = None) -> PyResult<PyIter> {
        let inner = self.inner(py);
        let keys = extract_compact_keys(py, keys)?;
        let fctx = FetchContext::new(parse_fetch_mode(py, fetch_mode)?);
        let iter = into_local_anyhow(
            inner.get_content_iter(fctx, keys.into_iter().map(CompactKey::into_key).collect()),
        )
        .map_pyerr(py)?;
        let iter = into_local_anyhow_iter(iter).map(|result| result.map(|(key, value)| (key, value.to_bytes())));
        PyIter::new_custom(py, iter, |py, (key, value): (types::Key, Bytes)| {
            let item = PyTuple::new(
                py,
                &[
                    compact_key_to_py_object(py, CompactKey::from_key(key))?,
                    PyBytes::new(py, value.as_ref()).into_object(),
                ],
            );
            Ok(item.into_object())
        })
    }

    /// get_local_content(path, node) -> None | bytes
    def get_local_content(&self, path: &str, id: PyBytes) -> PyResult<Option<PyBytes>> {
        let inner = self.inner(py);
        let path = RepoPath::from_str(path).map_pyerr(py)?;
        let id = extract_id(py, &id)?;
        let result = into_local_anyhow(py.allow_threads(|| {
            inner
                .get_local_content(path, id)
                .map(|r| r.map(|blob| blob.into_bytes()))
        }))
        .map_pyerr(py)?;
        Ok(result.map(|blob: Bytes| PyBytes::new(py, blob.as_ref())))
    }

    /// get_content(path, node, fetch_mode = (AllowRemote)) -> bytes
    def get_content(&self, path: &str, id: PyBytes, fetch_mode: Option<u16> = None) -> PyResult<PyBytes> {
        let inner = self.inner(py);
        let path = RepoPath::from_str(path).map_pyerr(py)?;
        let id = extract_id(py, &id)?;
        let fctx = FetchContext::new(parse_fetch_mode(py, fetch_mode)?);
        let result = into_local_anyhow(py.allow_threads(|| {
            inner.get_content(fctx, path, id).map(|r| r.into_bytes())
        }))
        .map_pyerr(py)?;
        Ok(PyBytes::new(py, result.as_ref()))
    }

    /// prefetch(keys)
    def prefetch(&self, keys: PyList) -> PyResult<PyNone> {
        let inner = self.inner(py);
        let keys = extract_compact_keys(py, keys)?;
        into_local_anyhow(
            py.allow_threads(|| inner.prefetch(keys.into_iter().map(CompactKey::into_key).collect())),
        )
        .map_pyerr(py)?;
        Ok(PyNone)
    }

    def flush(&self) -> PyResult<PyNone> {
        let inner = self.inner(py);
        into_local_anyhow(py.allow_threads(|| inner.flush())).map_pyerr(py)?;
        Ok(PyNone)
    }

    def refresh(&self) -> PyResult<PyNone> {
        let inner = self.inner(py);
        into_local_anyhow(py.allow_threads(|| inner.refresh())).map_pyerr(py)?;
        Ok(PyNone)
    }

    def format(&self) -> PyResult<&'static str> {
        let inner = self.inner(py);
        Ok(serialization_format_name(inner.format()))
    }

    def statistics(&self) -> PyResult<Vec<(String, usize)>> {
        let inner = self.inner(py);
        Ok(inner.statistics())
    }

    def type_name(&self) -> PyResult<String> {
        let inner = self.inner(py);
        Ok(inner.type_name().into_owned())
    }

    @staticmethod
    def from_store(store: ImplInto<Arc<dyn NativeKeyStore>>) -> PyResult<Self> {
        let inner = store.into();
        Self::create_instance(py, inner)
    }
});

py_class!(pub class FileStore |py| {
    data inner: Arc<dyn NativeFileStore>;

    /// get_rename_iter(keys) -> Iterable[Tuple[Key, Key]]
    def get_rename_iter(&self, keys: PyList) -> PyResult<PyIter> {
        let inner = self.inner(py);
        let keys = extract_compact_keys(py, keys)?;
        let iter = into_local_anyhow(
            inner.get_rename_iter(keys.into_iter().map(CompactKey::into_key).collect()),
        )
        .map_pyerr(py)?;
        PyIter::new_custom(py, into_local_anyhow_iter(iter), |py, (k1, k2): (types::Key, types::Key)| {
            let item = PyTuple::new(
                py,
                &[
                    compact_key_to_py_object(py, CompactKey::from_key(k1))?,
                    compact_key_to_py_object(py, CompactKey::from_key(k2))?,
                ],
            );
            Ok(item.into_object())
        })
    }

    /// get_hg_parents(path, node) -> List[node]
    /// This is only used by legacy Hg logic and is incompatible with Git.
    def get_hg_parents(&self, path: &str, id: PyBytes) -> PyResult<PyList> {
        let inner = self.inner(py);
        let path = RepoPath::from_str(path).map_pyerr(py)?;
        let id = extract_id(py, &id)?;
        let result = into_local_anyhow(py.allow_threads(|| inner.get_hg_parents(path, id)))
            .map_pyerr(py)?;
        decode_ids(py, result)
    }

    /// get_hg_raw_content(path, node) -> bytes
    /// This is only used by legacy Hg logic and is incompatible with Git.
    def get_hg_raw_content(&self, path: &str, id: PyBytes) -> PyResult<PyBytes> {
        let inner = self.inner(py);
        let path = RepoPath::from_str(path).map_pyerr(py)?;
        let id = extract_id(py, &id)?;
        let result = into_local_anyhow(py.allow_threads(|| inner.get_hg_raw_content(path, id)))
            .map_pyerr(py)?;
        Ok(PyBytes::new(py, result.as_ref()))
    }

    /// get_hg_flags(path, node) -> int
    /// This is only used by legacy Hg logic and is incompatible with Git.
    def get_hg_flags(&self, path: &str, id: PyBytes) -> PyResult<u32> {
        let inner = self.inner(py);
        let path = RepoPath::from_str(path).map_pyerr(py)?;
        let id = extract_id(py, &id)?;
        let result =
            into_local_anyhow(py.allow_threads(|| inner.get_hg_flags(path, id))).map_pyerr(py)?;
        Ok(result)
    }

    /// Upload LFS files specified by the keys.
    /// This is called before push.
    def upload_lfs(&self, keys: PyList) -> PyResult<PyNone> {
        let inner = self.inner(py);
        let keys = extract_compact_keys(py, keys)?;
        into_local_anyhow(py.allow_threads(|| {
            inner.upload_lfs(keys.into_iter().map(CompactKey::into_key).collect())
        }))
        .map_pyerr(py)?;
        Ok(PyNone)
    }

    /// insert_file(opts, path: str, data: bytes) -> node
    /// opts: {parents: List[node], hg_flags: int}
    ///
    /// Check `storemodel::FileStore` for details.
    def insert_file(&self, opts: PyDict, path: &str, data: PyBytes) -> PyResult<PyBytes> {
        let inner = self.inner(py);
        let opts = extract_insert_opts(py, opts)?;
        let path = RepoPath::from_str(path).map_pyerr(py)?;
        let data = data.data(py);
        let id = into_local_anyhow(py.allow_threads(|| inner.insert_file(opts, path, data.to_vec().into())))
            .map_pyerr(py)?;
        Ok(PyBytes::new(py, id.as_ref()))
    }

    def flush(&self) -> PyResult<PyNone> {
        let inner = self.inner(py);
        into_local_anyhow(py.allow_threads(|| inner.flush())).map_pyerr(py)?;
        Ok(PyNone)
    }

    def as_key_store(&self) -> PyResult<KeyStore> {
        let inner = self.inner(py);
        let store = inner.clone_key_store();
        KeyStore::create_instance(py, store.into())
    }

    def type_name(&self) -> PyResult<String> {
        let inner = self.inner(py);
        Ok(inner.type_name().into_owned())
    }

    @staticmethod
    def from_store(store: ImplInto<Arc<dyn NativeFileStore>>) -> PyResult<Self> {
        let inner = store.into();
        Self::create_instance(py, inner)
    }
});

py_class!(pub class TreeEntry |py| {
    data inner: Arc<dyn NativeTreeEntry>;

    def __iter__(&self) -> PyResult<PyIter> {
        let inner = self.inner(py);
        let iter = into_local_anyhow(inner.iter_owned()).map_pyerr(py)?;
        PyIter::new_custom(py, into_local_anyhow_iter(iter), |py, item| tree_item_to_py_object(py, item))
    }

    /// lookup(name) -> (node, flag) | None
    def lookup(&self, name: &str) -> PyResult<Option<PyObject>> {
        let inner = self.inner(py);
        let name = PathComponent::from_str(name).map_pyerr(py)?;
        let result = into_local_anyhow(inner.lookup(name)).map_pyerr(py)?;
        result
            .map(|(id, flag)| tree_lookup_to_py_object(py, id, flag))
            .transpose()
    }
});

py_class!(pub class TreeStore |py| {
    data inner: Arc<dyn NativeTreeStore>;

    /// get_local_tree(path, node) -> TreeEntry
    def get_local_tree(&self, path: &str, id: PyBytes) -> PyResult<Option<TreeEntry>> {
        let inner = self.inner(py);
        let path = RepoPath::from_str(path).map_pyerr(py)?;
        let id = extract_id(py, &id)?;
        match into_local_anyhow(py.allow_threads(|| inner.get_local_tree(path, id))).map_pyerr(py)? {
            Some(entry) => Ok(Some(TreeEntry::create_instance(py, entry)?)),
            None => Ok(None),
        }
    }

    /// get_remote_tree_iter(keys) -> Iterator[Tuple[Key, TreeEntry]]
    def get_remote_tree_iter(&self, keys: PyList) -> PyResult<PyIter> {
        let inner = self.inner(py);
        let keys = extract_compact_keys(py, keys)?;
        let iter = into_local_anyhow(
            inner.get_remote_tree_iter(keys.into_iter().map(CompactKey::into_key).collect()),
        )
        .map_pyerr(py)?;
        PyIter::new_custom(
            py,
            into_local_anyhow_iter(iter),
            |py, (key, entry): (types::Key, Arc<dyn NativeTreeEntry>)| {
            let item = PyTuple::new(
                py,
                &[
                    compact_key_to_py_object(py, CompactKey::from_key(key))?,
                    TreeEntry::create_instance(py, entry)?.into_object(),
                ],
            );
            Ok(item.into_object())
        })
    }

    /// get_tree_iter(keys, fetch_mode) -> Iterator[Tuple[Key, TreeEntry]]
    def get_tree_iter(&self, keys: PyList, fetch_mode: Option<u16> = None) -> PyResult<PyIter> {
        let inner = self.inner(py);
        let keys = extract_compact_keys(py, keys)?;
        let fctx = FetchContext::new(parse_fetch_mode(py, fetch_mode)?);
        let iter = into_local_anyhow(
            inner.get_tree_iter(fctx, keys.into_iter().map(CompactKey::into_key).collect()),
        )
        .map_pyerr(py)?;
        PyIter::new_custom(
            py,
            into_local_anyhow_iter(iter),
            |py, (key, entry): (types::Key, Arc<dyn NativeTreeEntry>)| {
            let item = PyTuple::new(
                py,
                &[
                    compact_key_to_py_object(py, CompactKey::from_key(key))?,
                    TreeEntry::create_instance(py, entry)?.into_object(),
                ],
            );
            Ok(item.into_object())
        })
    }

    /// insert_tree(opts, path: str, items: [(name, node, flag)]) -> node
    /// flag: 'directory' | {'file': 'regular' | 'executable' | 'symlink' | 'git_submodule'})
    /// opts: {parents: List[node], hg_flags: int}
    ///
    /// Check `storemodel::TreeStore` for details.
    def insert_tree(&self, opts: PyDict, path: &str, items: PyList) -> PyResult<PyBytes> {
        let inner = self.inner(py);
        let opts = extract_insert_opts(py, opts)?;
        let path = RepoPath::from_str(path).map_pyerr(py)?;
        let items = extract_tree_items(py, items)?;
        let id = into_local_anyhow(py.allow_threads(|| inner.insert_tree(opts, path, items)))
            .map_pyerr(py)?;
        Ok(PyBytes::new(py, id.as_ref()))
    }

    /// insert_data(opts, path, data: bytes) -> node
    /// opts: {parents: List[node], hg_flags: int}
    ///
    /// The callsite takes care of serialization.
    /// `data` does not include Git or Hg SHA1 headers.
    ///
    /// Check `storemodel::KeyStore` for details.
    def insert_data(&self, opts: PyDict, path: &str, data: PyBytes) -> PyResult<PyBytes> {
        let mut opts = extract_insert_opts(py, opts)?;
        opts.kind = Kind::Tree;
        let path = RepoPath::from_str(path).map_pyerr(py)?;
        let data = data.data(py);
        let inner = self.inner(py);
        let id = into_local_anyhow(py.allow_threads(|| inner.insert_data(opts, path, data.to_vec().into())))
            .map_pyerr(py)?;
        Ok(PyBytes::new(py, id.as_ref()))
    }

    def flush(&self) -> PyResult<PyNone> {
        let inner = self.inner(py);
        into_local_anyhow(py.allow_threads(|| inner.flush())).map_pyerr(py)?;
        Ok(PyNone)
    }

    def format(&self) -> PyResult<&'static str> {
        let inner = self.inner(py);
        Ok(serialization_format_name(inner.format()))
    }

    def as_key_store(&self) -> PyResult<KeyStore> {
        let inner = self.inner(py);
        let store = inner.clone_key_store();
        KeyStore::create_instance(py, store.into())
    }

    def type_name(&self) -> PyResult<String> {
        let inner = self.inner(py);
        Ok(inner.type_name().into_owned())
    }

    @staticmethod
    def from_store(store: ImplInto<Arc<dyn NativeTreeStore>>) -> PyResult<Self> {
        let inner = store.into();
        Self::create_instance(py, inner)
    }
});

fn deserialize_tree(py: Python, data: PyBytes, format: PyObject) -> PyResult<PyList> {
    let data = Bytes::copy_from_slice(data.data(py));
    let format = extract_serialization_format(py, &format)?;
    let tree_entry = into_local_anyhow(storemodel::basic_parse_tree(data, format)).map_pyerr(py)?;
    let iter = into_local_anyhow(tree_entry.iter_owned()).map_pyerr(py)?;
    let result = into_local_anyhow(iter.collect::<Result<Vec<_>, _>>()).map_pyerr(py)?;
    decode_tree_items(py, result)
}

fn serialize_tree(py: Python, items: PyList, format: PyObject) -> PyResult<PyBytes> {
    let items = extract_tree_items(py, items)?;
    let format = extract_serialization_format(py, &format)?;
    let bytes = into_local_anyhow(storemodel::basic_serialize_tree(items, format)).map_pyerr(py)?;
    Ok(PyBytes::new(py, bytes.as_ref()))
}

fn extract_serialization_format(py: Python, value: &PyObject) -> PyResult<SerializationFormat> {
    if let Ok(text) = String::extract(py, value) {
        return parse_serialization_format_text(py, &text);
    }

    if let Ok(bytes) = PyBytes::extract(py, value) {
        return parse_serialization_format_bytes(py, bytes.data(py));
    }

    Err(PyErr::new::<exc::TypeError, _>(
        py,
        "format must be 'hg' or 'git'",
    ))
}

fn parse_serialization_format_text(py: Python, value: &str) -> PyResult<SerializationFormat> {
    parse_serialization_format_bytes(py, value.as_bytes())
}

fn parse_serialization_format_bytes(py: Python, value: &[u8]) -> PyResult<SerializationFormat> {
    match value {
        b"hg" => Ok(SerializationFormat::Hg),
        b"git" => Ok(SerializationFormat::Git),
        _ => Err(PyErr::new::<exc::ValueError, _>(
            py,
            format!(
                "unsupported format {:?}; expected 'hg' or 'git'",
                String::from_utf8_lossy(value)
            ),
        )),
    }
}

fn serialization_format_name(format: SerializationFormat) -> &'static str {
    match format {
        SerializationFormat::Hg => "hg",
        SerializationFormat::Git => "git",
    }
}

fn parse_fetch_mode(py: Python, value: Option<u16>) -> PyResult<FetchMode> {
    match value {
        Some(bits) => FetchMode::from_bits(bits).ok_or_else(|| {
            PyErr::new::<exc::ValueError, _>(py, format!("invalid fetch mode bits: {bits}"))
        }),
        None => Ok(FetchMode::AllowRemote),
    }
}

fn extract_id(py: Python, value: &PyBytes) -> PyResult<Id20> {
    Id20::from_slice(value.data(py)).map_pyerr(py)
}

fn decode_id(py: Python, id: &Id20) -> PyBytes {
    PyBytes::new(py, id.as_ref())
}

fn decode_ids(py: Python, ids: Vec<Id20>) -> PyResult<PyList> {
    let ids = ids
        .into_iter()
        .map(|id| decode_id(py, &id).into_object())
        .collect::<Vec<_>>();
    Ok(PyList::new(py, &ids))
}

fn extract_compact_keys(py: Python, keys: PyList) -> PyResult<Vec<CompactKey>> {
    keys.iter(py)
        .map(|value| extract_compact_key(py, &value))
        .collect()
}

fn extract_compact_key(py: Python, value: &PyObject) -> PyResult<CompactKey> {
    let tuple = <&PyTuple>::extract(py, value)?;
    let items = tuple.as_slice(py);
    if items.len() != 2 {
        return Err(PyErr::new::<exc::ValueError, _>(
            py,
            "compact key must be a (path, node) tuple",
        ));
    }

    let path = <PyPathBuf>::extract(py, &items[0])?;
    let path = path.to_repo_path().map_pyerr(py)?.to_owned();
    let node = <PyBytes>::extract(py, &items[1])?;
    let node = extract_id(py, &node)?;
    Ok(CompactKey::new(path, node))
}

fn compact_key_to_py_object(py: Python, key: CompactKey) -> PyResult<PyObject> {
    let path = PyPathBuf::from(key.path().as_repo_path());
    let item = PyTuple::new(
        py,
        &[
            path.to_py_object(py).into_object(),
            decode_id(py, key.hgid()).into_object(),
        ],
    );
    Ok(item.into_object())
}

fn decode_tree_items(
    py: Python,
    items: Vec<(PathComponentBuf, Id20, TreeItemFlag)>,
) -> PyResult<PyList> {
    let items = items
        .into_iter()
        .map(|item| tree_item_to_py_object(py, item))
        .collect::<PyResult<Vec<_>>>()?;
    Ok(PyList::new(py, &items))
}

fn tree_item_to_py_object(
    py: Python,
    (name, id, flag): (PathComponentBuf, Id20, TreeItemFlag),
) -> PyResult<PyObject> {
    let item = PyTuple::new(
        py,
        &[
            name.into_string().into_py_object(py).into_object(),
            decode_id(py, &id).into_object(),
            tree_item_flag_to_py_object(py, flag)?,
        ],
    );
    Ok(item.into_object())
}

fn tree_lookup_to_py_object(py: Python, id: Id20, flag: TreeItemFlag) -> PyResult<PyObject> {
    let item = PyTuple::new(
        py,
        &[
            decode_id(py, &id).into_object(),
            tree_item_flag_to_py_object(py, flag)?,
        ],
    );
    Ok(item.into_object())
}

fn tree_item_flag_to_py_object(py: Python, flag: TreeItemFlag) -> PyResult<PyObject> {
    match flag {
        TreeItemFlag::Directory => Ok(PyString::new(py, "directory").into_object()),
        TreeItemFlag::File(file_type) => {
            let dict = PyDict::new(py);
            dict.set_item(py, "file", file_type_name(file_type))?;
            Ok(dict.into_object())
        }
    }
}

fn extract_tree_items(
    py: Python,
    items: PyList,
) -> PyResult<Vec<(PathComponentBuf, Id20, TreeItemFlag)>> {
    items
        .iter(py)
        .map(|value| extract_tree_item(py, &value))
        .collect()
}

fn extract_tree_item(
    py: Python,
    value: &PyObject,
) -> PyResult<(PathComponentBuf, Id20, TreeItemFlag)> {
    let tuple = <&PyTuple>::extract(py, value)?;
    let items = tuple.as_slice(py);
    if items.len() != 3 {
        return Err(PyErr::new::<exc::ValueError, _>(
            py,
            "tree item must be a (name, node, flag) tuple",
        ));
    }

    let name = String::extract(py, &items[0])?;
    let name = PathComponentBuf::from_string(name).map_pyerr(py)?;
    let node = <PyBytes>::extract(py, &items[1])?;
    let node = extract_id(py, &node)?;
    let flag = extract_tree_item_flag(py, &items[2])?;
    Ok((name, node, flag))
}

fn extract_tree_item_flag(py: Python, value: &PyObject) -> PyResult<TreeItemFlag> {
    if let Ok(text) = String::extract(py, value) {
        return parse_tree_item_flag_text(py, &text);
    }

    if let Ok(bytes) = PyBytes::extract(py, value) {
        let text = std::str::from_utf8(bytes.data(py)).map_err(|err| {
            PyErr::new::<exc::ValueError, _>(py, format!("invalid tree item flag bytes: {err}"))
        })?;
        return parse_tree_item_flag_text(py, text);
    }

    if let Ok(dict) = PyDict::extract(py, value) {
        if let Some(file_type) = dict.get_item(py, "file") {
            let file_type = String::extract(py, &file_type)?;
            return Ok(TreeItemFlag::File(parse_file_type_text(py, &file_type)?));
        }
    }

    Err(PyErr::new::<exc::TypeError, _>(
        py,
        "tree flag must be 'directory' or {'file': <type>} or legacy '', 'x', 'l', 'm'",
    ))
}

fn parse_tree_item_flag_text(py: Python, value: &str) -> PyResult<TreeItemFlag> {
    match value {
        "directory" => Ok(TreeItemFlag::Directory),
        "" | "regular" => Ok(TreeItemFlag::File(FileType::Regular)),
        "x" | "executable" => Ok(TreeItemFlag::File(FileType::Executable)),
        "l" | "symlink" => Ok(TreeItemFlag::File(FileType::Symlink)),
        "m" | "git_submodule" => Ok(TreeItemFlag::File(FileType::GitSubmodule)),
        _ => Err(PyErr::new::<exc::ValueError, _>(
            py,
            format!("unsupported tree item flag {value:?}"),
        )),
    }
}

fn file_type_name(file_type: FileType) -> &'static str {
    match file_type {
        FileType::Regular => "regular",
        FileType::Executable => "executable",
        FileType::Symlink => "symlink",
        FileType::GitSubmodule => "git_submodule",
    }
}

fn parse_file_type_text(py: Python, value: &str) -> PyResult<FileType> {
    match value {
        "regular" => Ok(FileType::Regular),
        "executable" => Ok(FileType::Executable),
        "symlink" => Ok(FileType::Symlink),
        "git_submodule" => Ok(FileType::GitSubmodule),
        _ => Err(PyErr::new::<exc::ValueError, _>(
            py,
            format!("unsupported file type {value:?}"),
        )),
    }
}

fn extract_insert_opts(py: Python, opts: PyDict) -> PyResult<InsertOpts> {
    let mut result = InsertOpts::default();

    if let Some(parents) = opts.get_item(py, "parents") {
        let parents = <PyList>::extract(py, &parents)?;
        result.parents = parents
            .iter(py)
            .map(|value| {
                let value = value.extract::<PyBytes>(py)?;
                extract_id(py, &value)
            })
            .collect::<PyResult<Vec<HgId>>>()?;
    }

    if let Some(kind) = opts.get_item(py, "kind") {
        let kind = String::extract(py, &kind)?;
        result.kind = match kind.as_str() {
            "file" => Kind::File,
            "tree" => Kind::Tree,
            _ => {
                return Err(PyErr::new::<exc::ValueError, _>(
                    py,
                    format!("unsupported insert kind {kind:?}"),
                ));
            }
        };
    }

    if let Some(forced_id) = opts.get_item(py, "forced_id") {
        if forced_id.extract::<PyNone>(py).is_err() {
            let forced_id = forced_id.extract::<PyBytes>(py)?;
            result.forced_id = Some(Box::new(extract_id(py, &forced_id)?));
        }
    }

    if let Some(hg_flags) = opts.get_item(py, "hg_flags") {
        result.hg_flags = hg_flags.extract::<u32>(py)?;
    }

    if let Some(read_before_write) = opts.get_item(py, "read_before_write") {
        result.read_before_write = read_before_write.extract::<bool>(py)?;
    }

    Ok(result)
}
