/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This software may be used and distributed according to the terms of the
 * GNU General Public License version 2.
 */

use std::collections::BTreeMap;
use std::fmt;

use cpython::*;
use cpython_ext::ResultPyErrExt;
use format_util::CommitFields as NativeCommitFields;
use format_util::GitCommitFields;
use format_util::HgCommitFields;
use format_util::HgTime;
use format_util::commit_text_to_fields;
use minibytes::Text;
use storemodel::SerializationFormat;
use types::Id20;
use types::hgid::NULL_ID;

fn into_py_result<T, E>(py: Python, result: Result<T, E>) -> PyResult<T>
where
    E: fmt::Display,
{
    result.map_err(|err| PyErr::new::<exc::RuntimeError, _>(py, format!("{err:#}")))
}

pub fn init_module(py: Python, package: &str) -> PyResult<PyModule> {
    let name = [package, "formatutil"].join(".");
    let m = PyModule::new(py, &name)?;
    m.add(
        py,
        "hg_commit_fields_to_text",
        py_fn!(py, hg_commit_fields_to_text(fields: PyDict)),
    )?;
    m.add(
        py,
        "git_commit_fields_to_text",
        py_fn!(py, git_commit_fields_to_text(fields: PyDict)),
    )?;
    m.add_class::<CommitFields>(py)?;
    m.add(
        py,
        "hg_sha1_digest",
        py_fn!(py, hg_sha1_digest(raw_text: PyBytes, p1: Option<PyBytes> = None, p2: Option<PyBytes> = None)),
    )?;
    m.add(
        py,
        "git_sha1_digest",
        py_fn!(py, git_sha1_digest(raw_text: PyBytes, kind: &str)),
    )?;
    Ok(m)
}

py_class!(pub class CommitFields |py| {
    data inner: Box<dyn NativeCommitFields>;

    /// Root tree SHA1.
    def root_tree(&self) -> PyResult<PyBytes> {
        let inner = self.inner(py);
        into_py_result(py, inner.root_tree()).map(|id| PyBytes::new(py, id.as_ref()))
    }

    /// Author name and email, like "Foo bar <foo@example.com>"
    def author_name(&self) -> PyResult<String> {
        let inner = self.inner(py);
        into_py_result(py, inner.author_name()).map(|s| s.to_owned())
    }

    /// Committer name and email, like "Foo bar <foo@example.com>"
    /// Returns `None` if committer is not explicitly tracked
    /// (i.e. hg format without committer_date extra).
    def committer_name(&self) -> PyResult<Option<String>> {
        let inner = self.inner(py);
        into_py_result(py, inner.committer_name()).map(|s| s.map(|s| s.to_owned()))
    }

    /// Author (creation) date.
    /// (UTC seconds since UNIX epoch, timezone offset in seconds)
    def author_date(&self) -> PyResult<(i64, i32)> {
        let inner = self.inner(py);
        into_py_result(py, inner.author_date()).map(hg_time_to_py)
    }

    /// Committer (modified) date.
    /// Returns `None` if committer is not explicitly tracked
    /// (i.e. hg format without committer_date extra).
    /// (UTC seconds since UNIX epoch, timezone offset in seconds)
    def committer_date(&self) -> PyResult<Option<(i64, i32)>> {
        let inner = self.inner(py);
        let time = into_py_result(py, inner.committer_date())?;
        Ok(time.map(hg_time_to_py))
    }

    /// Parent information. Order-preserved.
    /// Returns `None` if not tracked in the commit text (i.e. hg format).
    def parents(&self) -> PyResult<Option<PyList>> {
        let inner = self.inner(py);
        let parents = into_py_result(py, inner.parents())?;
        parents
            .map(|v| decode_ids(py, v))
            .transpose()
    }

    /// Changed files list, separated by space.
    /// Returns `None` if not tracked in the commit text (i.e. git format).
    def files(&self) -> PyResult<Option<PyList>> {
        let inner = self.inner(py);
        let files = into_py_result(py, inner.files())?;
        files
            .map(|v| decode_texts(py, v))
            .transpose()
    }

    /// extras() -> Dict[str, str]
    def extras(&self) -> PyResult<PyDict> {
        let inner = self.inner(py);
        into_py_result(py, inner.extras()).and_then(|v| decode_text_map(py, v))
    }

    /// Commit message encoded in UTF-8.
    def description(&self) -> PyResult<String> {
        let inner = self.inner(py);
        into_py_result(py, inner.description()).map(|s| s.to_owned())
    }

    /// Format of the commit.
    def format(&self) -> PyResult<String> {
        let inner = self.inner(py);
        Ok(format_to_py(inner.format()).to_string())
    }

    /// Raw text of the commit object.
    def raw_text(&self) -> PyResult<PyBytes> {
        let inner = self.inner(py);
        let text = inner.raw_text();
        Ok(PyBytes::new(py, text))
    }

    @staticmethod
    def from_text(text: String, format: &PyObject) -> PyResult<Self> {
        let inner = commit_text_to_fields(Text::from(text), extract_format(py, format)?);
        Self::create_instance(py, inner)
    }
});

fn hg_commit_fields_to_text(py: Python, fields: PyDict) -> PyResult<String> {
    extract_hg_commit_fields(py, fields)?
        .to_text()
        .map_err(|err| PyErr::new::<exc::RuntimeError, _>(py, format!("{err:#}")))
}

fn git_commit_fields_to_text(py: Python, fields: PyDict) -> PyResult<String> {
    extract_git_commit_fields(py, fields)?
        .to_text()
        .map_err(|err| PyErr::new::<exc::RuntimeError, _>(py, format!("{err:#}")))
}

fn hg_sha1_digest(
    py: Python,
    raw_text: PyBytes,
    p1: Option<PyBytes>,
    p2: Option<PyBytes>,
) -> PyResult<PyBytes> {
    let raw_text = raw_text.data(py);
    let p1 = p1
        .map(|id| extract_id(py, id))
        .transpose()?
        .unwrap_or(NULL_ID);
    let p2 = p2
        .map(|id| extract_id(py, id))
        .transpose()?
        .unwrap_or(NULL_ID);
    let id = format_util::hg_sha1_digest(raw_text, &p1, &p2);
    Ok(PyBytes::new(py, id.as_ref()))
}

fn git_sha1_digest(py: Python, raw_text: PyBytes, kind: &str) -> PyResult<PyBytes> {
    let raw_text = raw_text.data(py);
    let id = format_util::git_sha1_digest(raw_text, kind);
    Ok(PyBytes::new(py, id.as_ref()))
}

impl CommitFields {
    pub fn from_native(py: Python, fields: Box<dyn NativeCommitFields>) -> PyResult<Self> {
        Self::create_instance(py, fields)
    }
}

fn hg_time_to_py(time: HgTime) -> (i64, i32) {
    (time.unixtime, time.offset)
}

fn extract_hg_time(py: Python, value: &PyObject) -> PyResult<HgTime> {
    let tuple = value.extract::<PyTuple>(py)?;
    if tuple.len(py) != 2 {
        return Err(PyErr::new::<exc::ValueError, _>(
            py,
            "date must be a (timestamp, tz_offset) tuple",
        ));
    }
    let unixtime = tuple.get_item(py, 0).extract::<f64>(py)? as i64;
    let offset = tuple.get_item(py, 1).extract::<i32>(py)?;
    Ok(HgTime { unixtime, offset })
}

fn decode_ids(py: Python, ids: &[Id20]) -> PyResult<PyList> {
    let ids = ids
        .iter()
        .map(|id| PyBytes::new(py, id.as_ref()).into_object())
        .collect::<Vec<_>>();
    Ok(PyList::new(py, &ids))
}

fn extract_ids(py: Python, ids: PyList) -> PyResult<Vec<Id20>> {
    ids.iter(py)
        .map(|id| {
            let id = id.extract::<PyBytes>(py)?;
            extract_id(py, id)
        })
        .collect()
}

fn extract_id(py: Python, id: PyBytes) -> PyResult<Id20> {
    Id20::from_slice(id.data(py)).map_pyerr(py)
}

fn decode_texts(py: Python, texts: &[Text]) -> PyResult<PyList> {
    let texts = texts
        .iter()
        .map(|text| text.to_string().into_py_object(py).into_object())
        .collect::<Vec<_>>();
    Ok(PyList::new(py, &texts))
}

fn extract_texts(py: Python, texts: PyList) -> PyResult<Vec<Text>> {
    texts
        .iter(py)
        .map(|text| text.extract::<String>(py).map(Text::from))
        .collect()
}

fn decode_text_map(py: Python, map: &BTreeMap<Text, Text>) -> PyResult<PyDict> {
    let dict = PyDict::new(py);
    for (key, value) in map {
        dict.set_item(py, key.to_string(), value.to_string())?;
    }
    Ok(dict)
}

fn extract_text_map(py: Python, value: PyDict) -> PyResult<BTreeMap<Text, Text>> {
    let mut decoded = BTreeMap::new();
    for item in value.items(py).iter() {
        decoded.insert(
            Text::from(item.0.extract::<String>(py)?),
            Text::from(item.1.extract::<String>(py)?),
        );
    }
    Ok(decoded)
}

fn format_to_py(format: SerializationFormat) -> &'static str {
    match format {
        SerializationFormat::Hg => "hg",
        SerializationFormat::Git => "git",
    }
}

fn extract_format(py: Python, value: &PyObject) -> PyResult<SerializationFormat> {
    if let Ok(text) = value.extract::<String>(py) {
        return match text.as_str() {
            "hg" => Ok(SerializationFormat::Hg),
            "git" => Ok(SerializationFormat::Git),
            _ => Err(PyErr::new::<exc::ValueError, _>(
                py,
                format!(
                    "unsupported format() value {:?}; expected 'hg' or 'git'",
                    text
                ),
            )),
        };
    }

    if let Ok(bytes) = value.extract::<PyBytes>(py) {
        return match bytes.data(py) {
            b"hg" => Ok(SerializationFormat::Hg),
            b"git" => Ok(SerializationFormat::Git),
            _ => Err(PyErr::new::<exc::ValueError, _>(
                py,
                format!(
                    "unsupported format() value {:?}; expected 'hg' or 'git'",
                    String::from_utf8_lossy(bytes.data(py)),
                ),
            )),
        };
    }

    Err(PyErr::new::<exc::TypeError, _>(
        py,
        "format() must return 'hg' or 'git'",
    ))
}

fn extract_hg_commit_fields(py: Python, fields: PyDict) -> PyResult<HgCommitFields> {
    let tree = extract_id(
        py,
        fields
            .get_item(py, "tree")
            .ok_or_else(|| PyErr::new::<exc::KeyError, _>(py, "missing field 'tree'"))?
            .extract::<PyBytes>(py)?,
    )?;
    let author = Text::from(
        fields
            .get_item(py, "author")
            .ok_or_else(|| PyErr::new::<exc::KeyError, _>(py, "missing field 'author'"))?
            .extract::<String>(py)?,
    );
    let date_obj = fields
        .get_item(py, "date")
        .ok_or_else(|| PyErr::new::<exc::KeyError, _>(py, "missing field 'date'"))?;
    let date = extract_hg_time(py, &date_obj)?;
    let extras = fields
        .get_item(py, "extras")
        .ok_or_else(|| PyErr::new::<exc::KeyError, _>(py, "missing field 'extras'"))?
        .extract::<PyDict>(py)
        .and_then(|dict| extract_text_map(py, dict))?;
    let files = fields
        .get_item(py, "files")
        .ok_or_else(|| PyErr::new::<exc::KeyError, _>(py, "missing field 'files'"))?
        .extract::<PyList>(py)
        .and_then(|list| extract_texts(py, list))?;
    let message = Text::from(
        fields
            .get_item(py, "message")
            .ok_or_else(|| PyErr::new::<exc::KeyError, _>(py, "missing field 'message'"))?
            .extract::<String>(py)?,
    );
    Ok(HgCommitFields {
        tree,
        author,
        date,
        extras,
        files,
        message,
    })
}

fn extract_git_commit_fields(py: Python, fields: PyDict) -> PyResult<GitCommitFields> {
    let tree = extract_id(
        py,
        fields
            .get_item(py, "tree")
            .ok_or_else(|| PyErr::new::<exc::KeyError, _>(py, "missing field 'tree'"))?
            .extract::<PyBytes>(py)?,
    )?;
    let parents = fields
        .get_item(py, "parents")
        .ok_or_else(|| PyErr::new::<exc::KeyError, _>(py, "missing field 'parents'"))?
        .extract::<PyList>(py)
        .and_then(|list| extract_ids(py, list))?;
    let author = Text::from(
        fields
            .get_item(py, "author")
            .ok_or_else(|| PyErr::new::<exc::KeyError, _>(py, "missing field 'author'"))?
            .extract::<String>(py)?,
    );
    let date_obj = fields
        .get_item(py, "date")
        .ok_or_else(|| PyErr::new::<exc::KeyError, _>(py, "missing field 'date'"))?;
    let date = extract_hg_time(py, &date_obj)?;
    let committer = Text::from(
        fields
            .get_item(py, "committer")
            .ok_or_else(|| PyErr::new::<exc::KeyError, _>(py, "missing field 'committer'"))?
            .extract::<String>(py)?,
    );
    let committer_date_obj = fields
        .get_item(py, "committer_date")
        .ok_or_else(|| PyErr::new::<exc::KeyError, _>(py, "missing field 'committer_date'"))?;
    let committer_date = extract_hg_time(py, &committer_date_obj)?;
    let message = Text::from(
        fields
            .get_item(py, "message")
            .ok_or_else(|| PyErr::new::<exc::KeyError, _>(py, "missing field 'message'"))?
            .extract::<String>(py)?,
    );
    let extras = fields
        .get_item(py, "extras")
        .ok_or_else(|| PyErr::new::<exc::KeyError, _>(py, "missing field 'extras'"))?
        .extract::<PyDict>(py)
        .and_then(|dict| extract_text_map(py, dict))?;
    Ok(GitCommitFields {
        tree,
        parents,
        author,
        date,
        committer,
        committer_date,
        message,
        extras,
    })
}
