/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This software may be used and distributed according to the terms of the
 * GNU General Public License version 2.
 */

use cpython::*;
pub fn init_module(py: Python, package: &str) -> PyResult<PyModule> {
    let name = [package, "pprint"].join(".");
    let m = PyModule::new(py, &name)?;
    m.add(py, "pformat", py_fn!(py, pformat(value: PyObject)))?;
    Ok(m)
}

fn pformat(py: Python, value: PyObject) -> PyResult<String> {
    let pprint = py.import("pprint")?;
    let formatted = pprint.call(py, "pformat", (value,), None)?;
    formatted.extract(py)
}
