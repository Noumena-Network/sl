/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This software may be used and distributed according to the terms of the
 * GNU General Public License version 2.
 */

use std::collections::BTreeMap;

use cpython::*;
use cpython_ext::ResultPyErrExt;
use refencode::HgId;
use refencode::RefName;

pub fn init_module(py: Python, package: &str) -> PyResult<PyModule> {
    let name = [package, "refencode"].join(".");
    let m = PyModule::new(py, &name)?;

    m.add(
        py,
        "decodebookmarks",
        py_fn!(py, decodebookmarks(data: PyBytes)),
    )?;
    m.add(
        py,
        "decoderemotenames",
        py_fn!(py, decoderemotenames(data: PyBytes)),
    )?;
    m.add(
        py,
        "decodevisibleheads",
        py_fn!(py, decodevisibleheads(data: PyBytes)),
    )?;

    m.add(
        py,
        "encodebookmarks",
        py_fn!(py, encodebookmarks(namenodes: PyDict)),
    )?;
    m.add(
        py,
        "encoderemotenames",
        py_fn!(py, encoderemotenames(namenodes: PyDict)),
    )?;
    m.add(
        py,
        "encodevisibleheads",
        py_fn!(py, encodevisibleheads(namenodes: PyList)),
    )?;

    Ok(m)
}

fn decode_name_nodes(py: Python, decoded: BTreeMap<RefName, HgId>) -> PyResult<PyDict> {
    let dict = PyDict::new(py);
    for (name, node) in decoded {
        dict.set_item(py, name.to_string(), PyBytes::new(py, node.as_ref()))?;
    }
    Ok(dict)
}

fn extract_name_nodes(py: Python, namenodes: PyDict) -> PyResult<BTreeMap<RefName, HgId>> {
    let mut decoded = BTreeMap::new();
    for item in namenodes.items(py).iter() {
        let name = item.0.extract::<String>(py)?;
        let node = item.1.extract::<PyBytes>(py)?;
        decoded.insert(
            RefName::try_from(name).map_pyerr(py)?,
            HgId::from_slice(node.data(py)).map_pyerr(py)?,
        );
    }
    Ok(decoded)
}

fn decode_nodes(py: Python, decoded: Vec<HgId>) -> PyResult<PyList> {
    let nodes = decoded
        .into_iter()
        .map(|node| PyBytes::new(py, node.as_ref()).into_object())
        .collect::<Vec<_>>();
    Ok(PyList::new(py, &nodes))
}

fn extract_nodes(py: Python, nodes: PyList) -> PyResult<Vec<HgId>> {
    nodes
        .iter(py)
        .map(|node| {
            let node = node.extract::<PyBytes>(py)?;
            HgId::from_slice(node.data(py)).map_pyerr(py)
        })
        .collect()
}

fn decodebookmarks(py: Python, data: PyBytes) -> PyResult<PyDict> {
    let data = data.data(py);
    let decoded = refencode::decode_bookmarks(data).map_pyerr(py)?;
    decode_name_nodes(py, decoded)
}

fn decoderemotenames(py: Python, data: PyBytes) -> PyResult<PyDict> {
    let data = data.data(py);
    let decoded = refencode::decode_remotenames(data).map_pyerr(py)?;
    decode_name_nodes(py, decoded)
}

fn decodevisibleheads(py: Python, data: PyBytes) -> PyResult<PyList> {
    let data = data.data(py);
    let decoded = refencode::decode_visibleheads(data).map_pyerr(py)?;
    decode_nodes(py, decoded)
}

fn encodebookmarks(py: Python, namenodes: PyDict) -> PyResult<PyBytes> {
    let encoded = refencode::encode_bookmarks(&extract_name_nodes(py, namenodes)?);
    Ok(PyBytes::new(py, encoded.as_ref()))
}

fn encoderemotenames(py: Python, namenodes: PyDict) -> PyResult<PyBytes> {
    let encoded = refencode::encode_remotenames(&extract_name_nodes(py, namenodes)?);
    Ok(PyBytes::new(py, encoded.as_ref()))
}

fn encodevisibleheads(py: Python, nodes: PyList) -> PyResult<PyBytes> {
    let decoded = extract_nodes(py, nodes)?;
    let encoded = refencode::encode_visibleheads(&decoded);
    Ok(PyBytes::new(py, encoded.as_ref()))
}
