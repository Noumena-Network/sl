/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This software may be used and distributed according to the terms of the
 * GNU General Public License version 2.
 */

use anyhow::Result;
use cpython::FromPyObject;
use cpython::NoArgs;
use cpython::ObjectProtocol;
use cpython::PyBytes;
use cpython::PyClone;
use cpython::PyList;
use cpython::PyObject;
use cpython::Python;
use cpython::PythonObject;
use cpython::PythonObjectWithTypeObject;
use cpython::exc;
use cpython_ext::PyErr;
use cpython_ext::PyPathBuf;
use revisionstore::HgIdDataStore;
use revisionstore::LocalStore;
use revisionstore::RemoteDataStore;
use revisionstore::StoreKey;
use revisionstore::StoreResult;
use storemodel::SerializationFormat;

use crate::pythonutil::from_key_to_tuple;
use crate::pythonutil::from_tuple_to_key;

pub struct PythonHgIdDataStore {
    py_store: PyObject,
}

impl PythonHgIdDataStore {
    pub fn new(py_store: PyObject) -> Self {
        PythonHgIdDataStore { py_store }
    }
}

impl Clone for PythonHgIdDataStore {
    fn clone(&self) -> Self {
        let gil = Python::acquire_gil();
        let py = gil.python();
        Self {
            py_store: self.py_store.clone_ref(py),
        }
    }
}

impl HgIdDataStore for PythonHgIdDataStore {
    fn get(&self, key: StoreKey) -> Result<StoreResult<Vec<u8>>> {
        let key = match key {
            StoreKey::HgId(key) => key,
            contentkey => return Ok(StoreResult::NotFound(contentkey)),
        };

        let gil = Python::acquire_gil();
        let py = gil.python();
        let py_name = PyPathBuf::from(key.path.as_repo_path());
        let py_node = PyBytes::new(py, key.hgid.as_ref());

        let py_data = match self
            .py_store
            .call_method(py, "get", (py_name, py_node), None)
        {
            Ok(data) => data,
            Err(py_err) => {
                if py_err.get_type(py) == exc::KeyError::type_object(py) {
                    return Ok(StoreResult::NotFound(StoreKey::hgid(key)));
                } else {
                    return Err(PyErr::from(py_err).into());
                }
            }
        };

        let py_bytes = PyBytes::extract(py, &py_data).map_err(PyErr::from)?;

        Ok(StoreResult::Found(py_bytes.data(py).to_vec()))
    }

    fn refresh(&self) -> Result<()> {
        let gil = Python::acquire_gil();
        let py = gil.python();
        match self
            .py_store
            .call_method(py, "markforrefresh", NoArgs, None)
        {
            Ok(_) => Ok(()),
            Err(py_err) => Err(PyErr::from(py_err).into()),
        }
    }
}

impl RemoteDataStore for PythonHgIdDataStore {
    fn prefetch(&self, keys: &[StoreKey]) -> Result<Vec<StoreKey>> {
        let gil = Python::acquire_gil();
        let py = gil.python();
        let py_keys = keys
            .iter()
            .filter_map(|key| match key {
                StoreKey::HgId(key) => {
                    let py_name = PyPathBuf::from(key.path.as_repo_path());
                    let py_node = PyBytes::new(py, key.hgid.as_ref());
                    Some((py_name, py_node))
                }
                StoreKey::Content(_, _) => None,
            })
            .collect::<Vec<_>>();

        self.py_store
            .call_method(py, "prefetch", (py_keys,), None)
            .map_err(PyErr::from)?;

        self.get_missing(keys)
    }

    fn upload(&self, keys: &[StoreKey]) -> Result<Vec<StoreKey>> {
        Ok(keys.to_vec())
    }
}

impl LocalStore for PythonHgIdDataStore {
    fn get_missing(&self, keys: &[StoreKey]) -> Result<Vec<StoreKey>> {
        let gil = Python::acquire_gil();
        let py = gil.python();

        let py_missing = PyList::new(py, &[]);
        for key in keys.iter() {
            match key {
                StoreKey::HgId(key) => {
                    let py_key = from_key_to_tuple(py, key);
                    py_missing.insert(py, py_missing.len(py), py_key.into_object());
                }
                StoreKey::Content(_, _) => continue,
            }
        }

        let py_missing = self
            .py_store
            .call_method(py, "getmissing", (py_missing,), None)
            .map_err(PyErr::from)?;
        let py_list = PyList::extract(py, &py_missing).map_err(PyErr::from)?;
        let missing = py_list
            .iter(py)
            .map(|k| {
                Ok(StoreKey::from(
                    from_tuple_to_key(py, &k).map_err(PyErr::from)?,
                ))
            })
            .collect::<Result<Vec<StoreKey>>>()?;
        Ok(missing)
    }
}

impl PythonHgIdDataStore {
    fn python_type_name(&self, py: Python) -> String {
        self.py_store.get_type(py).name(py).into_owned()
    }

    pub(crate) fn format(&self) -> SerializationFormat {
        let gil = Python::acquire_gil();
        let py = gil.python();
        let type_name = self.python_type_name(py);
        let format = match self.py_store.call_method(py, "format", NoArgs, None) {
            Ok(value) => parse_python_serialization_format(py, &value),
            Err(error) => Err(PyErr::from(error).into()),
        };
        match format {
            Ok(value) => value,
            Err(error) => panic!(
                "PythonHgIdDataStore {} must implement format() and return 'hg' or 'git': {}",
                type_name,
                error,
            ),
        }
    }
}

fn parse_python_serialization_format(
    py: Python,
    value: &PyObject,
) -> Result<SerializationFormat> {
    if let Ok(text) = String::extract(py, value) {
        return parse_serialization_format_text(&text);
    }

    if let Ok(bytes) = PyBytes::extract(py, value) {
        return parse_serialization_format_bytes(bytes.data(py));
    }

    Err(PyErr::from(cpython::PyErr::new::<exc::TypeError, _>(
        py,
        "format() must return 'hg' or 'git'",
    ))
    .into())
}

fn parse_serialization_format_text(value: &str) -> Result<SerializationFormat> {
    parse_serialization_format_bytes(value.as_bytes())
}

fn parse_serialization_format_bytes(value: &[u8]) -> Result<SerializationFormat> {
    match value {
        b"hg" => Ok(SerializationFormat::Hg),
        b"git" => Ok(SerializationFormat::Git),
        _ => Err(anyhow::anyhow!(
            "unsupported format() value {:?}; expected 'hg' or 'git'",
            String::from_utf8_lossy(value),
        )),
    }
}
