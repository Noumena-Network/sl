/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This software may be used and distributed according to the terms of the
 * GNU General Public License version 2.
 */

use std::sync::Arc;

use cpython::*;
use cpython_ext::ExtractInner;
use cpython_ext::PyPath;
use cpython_ext::PyPathBuf;
use cpython_ext::ResultPyErrExt;
use cpython_ext::convert::Serde;
use edenapi::ResponseMeta;
use edenapi_types::AnyFileContentId;
use edenapi_types::AnyId;
use edenapi_types::BonsaiChangesetId;
use edenapi_types::BonsaiFileChange;
use edenapi_types::BubbleStrategy;
use edenapi_types::BubbleUploadProperties;
use edenapi_types::CacheableSnapshot;
use edenapi_types::ContentId;
use edenapi_types::FetchSnapshotRequest;
use edenapi_types::FileContentTokenMetadata;
use edenapi_types::FileType;
use edenapi_types::GitSha1;
use edenapi_types::SnapshotRawData;
use edenapi_types::SnapshotRawFiles;
use edenapi_types::UploadSnapshotResponse;
use edenapi_types::UploadToken;
use edenapi_types::UploadTokenData;
use edenapi_types::UploadTokenMetadata;
use edenapi_types::UploadTokenSignature;
use edenapi_types::UploadTreeEntry;
use edenapi_types_generic::AnyFileContentId as GenericAnyFileContentId;
use edenapi_types_generic::AnyId as GenericAnyId;
use edenapi_types_generic::BonsaiChangesetId as GenericBonsaiChangesetId;
use edenapi_types_generic::BonsaiFileChange as GenericBonsaiFileChange;
use edenapi_types_generic::BubbleStrategy as GenericBubbleStrategy;
use edenapi_types_generic::BubbleUploadProperties as GenericBubbleUploadProperties;
use edenapi_types_generic::CacheableSnapshot as GenericCacheableSnapshot;
use edenapi_types_generic::ContentId as GenericContentId;
use edenapi_types_generic::FetchSnapshotRequest as GenericFetchSnapshotRequest;
use edenapi_types_generic::FileContentTokenMetadata as GenericFileContentTokenMetadata;
use edenapi_types_generic::FileType as GenericFileType;
use edenapi_types_generic::GitSha1 as GenericGitSha1;
use edenapi_types_generic::SnapshotRawData as GenericSnapshotRawData;
use edenapi_types_generic::SnapshotRawFiles as GenericSnapshotRawFiles;
use edenapi_types_generic::UploadSnapshotResponse as GenericUploadSnapshotResponse;
use edenapi_types_generic::UploadToken as GenericUploadToken;
use edenapi_types_generic::UploadTokenData as GenericUploadTokenData;
use edenapi_types_generic::UploadTokenMetadata as GenericUploadTokenMetadata;
use edenapi_types_generic::UploadTokenSignature as GenericUploadTokenSignature;
use pyrevisionstore::mutabledeltastore;
use revisionstore::HgIdMutableDeltaStore;
use types::Blake3;
use types::HgId;
use types::Key;
use types::Parents;
use types::RepoPathBuf;
use types::Sha1;
use types::Sha256;
use types_generic::Blake3 as GenericBlake3;
use types_generic::HgId as GenericHgId;
use types_generic::Key as GenericKey;
use types_generic::Parents as GenericParents;
use types_generic::RepoPathBuf as GenericRepoPathBuf;
use types_generic::Sha1 as GenericSha1;
use types_generic::Sha256 as GenericSha256;
use ::types as types_generic;
use ::edenapi_types as edenapi_types_generic;

pub fn to_path_generic(py: Python, name: &PyPath) -> PyResult<GenericRepoPathBuf> {
    name.to_repo_path()
        .map_pyerr(py)
        .map(|path| path.to_owned())
}

pub fn repo_path_buf_to_generic(path: &RepoPathBuf) -> GenericRepoPathBuf {
    GenericRepoPathBuf::from_string(path.to_string())
        .expect("sapling-py RepoPathBuf must satisfy generic RepoPathBuf invariants")
}

pub fn repo_path_buf_from_generic(path: &GenericRepoPathBuf) -> RepoPathBuf {
    RepoPathBuf::from_string(path.to_string())
        .expect("generic RepoPathBuf must satisfy sapling-py RepoPathBuf invariants")
}

pub fn hgid_to_generic(hgid: HgId) -> GenericHgId {
    GenericHgId::from_byte_array(hgid.into_byte_array())
}

pub fn hgid_from_generic(hgid: GenericHgId) -> HgId {
    HgId::from_byte_array(hgid.into_byte_array())
}

pub fn parents_to_generic(parents: Parents) -> GenericParents {
    let (p1, p2) = parents.into_nodes();
    GenericParents::new(hgid_to_generic(p1), hgid_to_generic(p2))
}

pub fn parents_from_generic(parents: GenericParents) -> Parents {
    let (p1, p2) = parents.into_nodes();
    Parents::new(hgid_from_generic(p1), hgid_from_generic(p2))
}

pub fn key_to_generic(key: &Key) -> GenericKey {
    GenericKey::new(
        repo_path_buf_to_generic(&key.path),
        hgid_to_generic(key.hgid),
    )
}

pub fn key_from_generic(key: GenericKey) -> Key {
    Key::new(
        repo_path_buf_from_generic(&key.path),
        hgid_from_generic(key.hgid),
    )
}

pub fn content_id_to_generic(content_id: ContentId) -> GenericContentId {
    GenericContentId::from_byte_array(content_id.into_byte_array())
}

pub fn content_id_from_generic(content_id: GenericContentId) -> ContentId {
    ContentId::from_byte_array(content_id.into_byte_array())
}

pub fn file_type_to_generic(file_type: FileType) -> GenericFileType {
    match file_type {
        FileType::Regular => GenericFileType::Regular,
        FileType::Executable => GenericFileType::Executable,
        FileType::Symlink => GenericFileType::Symlink,
    }
}

pub fn file_type_from_generic(file_type: GenericFileType) -> FileType {
    match file_type {
        GenericFileType::Regular => FileType::Regular,
        GenericFileType::Executable => FileType::Executable,
        GenericFileType::Symlink => FileType::Symlink,
    }
}

pub fn bonsai_changeset_id_to_generic(cs_id: BonsaiChangesetId) -> GenericBonsaiChangesetId {
    GenericBonsaiChangesetId::from_byte_array(cs_id.into_byte_array())
}

pub fn bonsai_changeset_id_from_generic(cs_id: GenericBonsaiChangesetId) -> BonsaiChangesetId {
    BonsaiChangesetId::from_byte_array(cs_id.into_byte_array())
}

pub fn git_sha1_to_generic(id: GitSha1) -> GenericGitSha1 {
    GenericGitSha1::from_byte_array(id.into_byte_array())
}

pub fn git_sha1_from_generic(id: GenericGitSha1) -> GitSha1 {
    GitSha1::from_byte_array(id.into_byte_array())
}

pub fn sha1_to_generic(id: Sha1) -> GenericSha1 {
    GenericSha1::from_byte_array(id.into_byte_array())
}

pub fn sha1_from_generic(id: GenericSha1) -> Sha1 {
    Sha1::from_byte_array(id.into_byte_array())
}

pub fn sha256_to_generic(id: Sha256) -> GenericSha256 {
    GenericSha256::from_byte_array(id.into_byte_array())
}

pub fn sha256_from_generic(id: GenericSha256) -> Sha256 {
    Sha256::from_byte_array(id.into_byte_array())
}

pub fn blake3_to_generic(id: Blake3) -> GenericBlake3 {
    GenericBlake3::from_byte_array(id.into_byte_array())
}

pub fn blake3_from_generic(id: GenericBlake3) -> Blake3 {
    Blake3::from_byte_array(id.into_byte_array())
}

pub fn any_file_content_id_to_generic(id: AnyFileContentId) -> GenericAnyFileContentId {
    match id {
        AnyFileContentId::ContentId(id) => {
            GenericAnyFileContentId::ContentId(content_id_to_generic(id))
        }
        AnyFileContentId::Sha1(id) => GenericAnyFileContentId::Sha1(sha1_to_generic(id)),
        AnyFileContentId::Sha256(id) => GenericAnyFileContentId::Sha256(sha256_to_generic(id)),
        AnyFileContentId::SeededBlake3(id) => {
            GenericAnyFileContentId::SeededBlake3(blake3_to_generic(id))
        }
    }
}

pub fn any_file_content_id_from_generic(id: GenericAnyFileContentId) -> AnyFileContentId {
    match id {
        GenericAnyFileContentId::ContentId(id) => {
            AnyFileContentId::ContentId(content_id_from_generic(id))
        }
        GenericAnyFileContentId::Sha1(id) => AnyFileContentId::Sha1(sha1_from_generic(id)),
        GenericAnyFileContentId::Sha256(id) => AnyFileContentId::Sha256(sha256_from_generic(id)),
        GenericAnyFileContentId::SeededBlake3(id) => {
            AnyFileContentId::SeededBlake3(blake3_from_generic(id))
        }
    }
}

pub fn any_id_to_generic(id: AnyId) -> GenericAnyId {
    match id {
        AnyId::AnyFileContentId(id) => {
            GenericAnyId::AnyFileContentId(any_file_content_id_to_generic(id))
        }
        AnyId::HgFilenodeId(id) => GenericAnyId::HgFilenodeId(hgid_to_generic(id)),
        AnyId::HgTreeId(id) => GenericAnyId::HgTreeId(hgid_to_generic(id)),
        AnyId::HgChangesetId(id) => GenericAnyId::HgChangesetId(hgid_to_generic(id)),
        AnyId::BonsaiChangesetId(id) => {
            GenericAnyId::BonsaiChangesetId(bonsai_changeset_id_to_generic(id))
        }
        AnyId::GitChangesetId(id) => GenericAnyId::GitChangesetId(git_sha1_to_generic(id)),
    }
}

pub fn any_id_from_generic(id: GenericAnyId) -> AnyId {
    match id {
        GenericAnyId::AnyFileContentId(id) => {
            AnyId::AnyFileContentId(any_file_content_id_from_generic(id))
        }
        GenericAnyId::HgFilenodeId(id) => AnyId::HgFilenodeId(hgid_from_generic(id)),
        GenericAnyId::HgTreeId(id) => AnyId::HgTreeId(hgid_from_generic(id)),
        GenericAnyId::HgChangesetId(id) => AnyId::HgChangesetId(hgid_from_generic(id)),
        GenericAnyId::BonsaiChangesetId(id) => {
            AnyId::BonsaiChangesetId(bonsai_changeset_id_from_generic(id))
        }
        GenericAnyId::GitChangesetId(id) => AnyId::GitChangesetId(git_sha1_from_generic(id)),
    }
}

pub fn upload_token_metadata_to_generic(
    metadata: UploadTokenMetadata,
) -> GenericUploadTokenMetadata {
    match metadata {
        UploadTokenMetadata::FileContentTokenMetadata(metadata) => {
            GenericUploadTokenMetadata::FileContentTokenMetadata(GenericFileContentTokenMetadata {
                content_size: metadata.content_size,
            })
        }
    }
}

pub fn upload_token_metadata_from_generic(
    metadata: GenericUploadTokenMetadata,
) -> UploadTokenMetadata {
    match metadata {
        GenericUploadTokenMetadata::FileContentTokenMetadata(metadata) => {
            UploadTokenMetadata::FileContentTokenMetadata(FileContentTokenMetadata {
                content_size: metadata.content_size,
            })
        }
    }
}

pub fn upload_token_to_generic(token: UploadToken) -> GenericUploadToken {
    GenericUploadToken {
        data: GenericUploadTokenData {
            id: any_id_to_generic(token.data.id),
            bubble_id: token.data.bubble_id,
            metadata: token.data.metadata.map(upload_token_metadata_to_generic),
        },
        signature: GenericUploadTokenSignature {
            signature: token.signature.signature,
        },
    }
}

pub fn upload_token_from_generic(token: GenericUploadToken) -> UploadToken {
    UploadToken {
        data: UploadTokenData {
            id: any_id_from_generic(token.data.id),
            bubble_id: token.data.bubble_id,
            metadata: token.data.metadata.map(upload_token_metadata_from_generic),
        },
        signature: UploadTokenSignature {
            signature: token.signature.signature,
        },
    }
}

pub fn bubble_strategy_to_generic(strategy: BubbleStrategy) -> GenericBubbleStrategy {
    match strategy {
        BubbleStrategy::CreateNew => GenericBubbleStrategy::CreateNew,
        BubbleStrategy::CreateWithCopyHint { bubble_id } => {
            GenericBubbleStrategy::CreateWithCopyHint { bubble_id }
        }
        BubbleStrategy::Reuse {
            bubble_id,
            keep_ttl,
        } => GenericBubbleStrategy::Reuse {
            bubble_id,
            keep_ttl,
        },
    }
}

pub fn bubble_upload_properties_to_generic(
    properties: BubbleUploadProperties,
) -> GenericBubbleUploadProperties {
    GenericBubbleUploadProperties {
        lifetime_secs: properties.lifetime_secs,
        strategy: bubble_strategy_to_generic(properties.strategy),
        labels: properties.labels,
    }
}

pub fn snapshot_raw_files_to_generic(files: SnapshotRawFiles) -> GenericSnapshotRawFiles {
    GenericSnapshotRawFiles {
        root: repo_path_buf_to_generic(&files.root),
        modified: files
            .modified
            .into_iter()
            .map(|(path, file_type)| {
                (
                    repo_path_buf_to_generic(&path),
                    file_type_to_generic(file_type),
                )
            })
            .collect(),
        added: files
            .added
            .into_iter()
            .map(|(path, file_type)| {
                (
                    repo_path_buf_to_generic(&path),
                    file_type_to_generic(file_type),
                )
            })
            .collect(),
        untracked: files
            .untracked
            .into_iter()
            .map(|(path, file_type)| {
                (
                    repo_path_buf_to_generic(&path),
                    file_type_to_generic(file_type),
                )
            })
            .collect(),
        removed: files
            .removed
            .into_iter()
            .map(|path| repo_path_buf_to_generic(&path))
            .collect(),
        missing: files
            .missing
            .into_iter()
            .map(|path| repo_path_buf_to_generic(&path))
            .collect(),
    }
}

pub fn snapshot_raw_data_to_generic(data: SnapshotRawData) -> GenericSnapshotRawData {
    GenericSnapshotRawData {
        hg_parents: parents_to_generic(data.hg_parents),
        files: snapshot_raw_files_to_generic(data.files),
        time: data.time,
        tz: data.tz,
        author: data.author,
    }
}

pub fn fetch_snapshot_request_to_generic(
    request: FetchSnapshotRequest,
) -> GenericFetchSnapshotRequest {
    GenericFetchSnapshotRequest {
        cs_id: bonsai_changeset_id_to_generic(request.cs_id),
    }
}

pub fn bonsai_file_change_from_generic(change: GenericBonsaiFileChange) -> BonsaiFileChange {
    match change {
        GenericBonsaiFileChange::Change {
            upload_token,
            file_type,
            copy_info,
        } => BonsaiFileChange::Change {
            upload_token: upload_token_from_generic(upload_token),
            file_type: file_type_from_generic(file_type),
            copy_info: copy_info.map(|(path, index)| (repo_path_buf_from_generic(&path), index)),
        },
        GenericBonsaiFileChange::Deletion => BonsaiFileChange::Deletion,
        GenericBonsaiFileChange::UntrackedChange {
            upload_token,
            file_type,
        } => BonsaiFileChange::UntrackedChange {
            upload_token: upload_token_from_generic(upload_token),
            file_type: file_type_from_generic(file_type),
        },
        GenericBonsaiFileChange::UntrackedDeletion => BonsaiFileChange::UntrackedDeletion,
    }
}

pub fn cacheable_snapshot_from_generic(snapshot: GenericCacheableSnapshot) -> CacheableSnapshot {
    CacheableSnapshot {
        hg_parents: parents_from_generic(snapshot.hg_parents),
        file_changes: snapshot
            .file_changes
            .into_iter()
            .map(|(path, change)| {
                (
                    repo_path_buf_from_generic(&path),
                    bonsai_file_change_from_generic(change),
                )
            })
            .collect(),
        author: snapshot.author,
        time: snapshot.time,
        tz: snapshot.tz,
        bubble_id: snapshot.bubble_id,
        labels: snapshot.labels,
        cached: snapshot.cached,
    }
}

pub fn upload_snapshot_response_from_generic(
    response: GenericUploadSnapshotResponse,
) -> UploadSnapshotResponse {
    UploadSnapshotResponse {
        changeset_token: upload_token_from_generic(response.changeset_token),
        bubble_id: response.bubble_id,
        bubble_expiration_timestamp: response.bubble_expiration_timestamp,
        snapshot_content_bytes: response.snapshot_content_bytes,
    }
}

pub fn to_path(py: Python, name: &PyPath) -> PyResult<RepoPathBuf> {
    to_path_generic(py, name).map(|path| repo_path_buf_from_generic(&path))
}

pub fn to_contentid(py: Python, content_id: &PyBytes) -> ContentId {
    let mut bytes = [0u8; ContentId::len()];
    bytes.copy_from_slice(&content_id.data(py)[0..ContentId::len()]);
    ContentId::from(bytes)
}

pub fn to_key(py: Python, path: &PyPath, hgid: HgId) -> PyResult<Key> {
    let path = to_path(py, path)?;
    Ok(Key::new(path, hgid))
}

pub fn to_key_generic(py: Python, path: &PyPath, hgid: HgId) -> PyResult<GenericKey> {
    let path = to_path_generic(py, path)?;
    Ok(GenericKey::new(path, hgid_to_generic(hgid)))
}

pub fn to_key_with_parents(
    py: Python,
    path: &PyPath,
    hgid: HgId,
    p1: HgId,
    p2: HgId,
) -> PyResult<(Key, Parents)> {
    let path = to_path(py, path)?;
    Ok((Key::new(path, hgid), Parents::new(p1, p2)))
}

pub fn to_trees_upload_item(
    py: Python,
    hgid: HgId,
    p1: HgId,
    p2: HgId,
    data: &PyBytes,
) -> PyResult<UploadTreeEntry> {
    Ok(UploadTreeEntry {
        node_id: hgid,
        data: data.data(py).to_vec(),
        parents: Parents::new(p1, p2),
        computed_node_id: None,
    })
}

pub fn to_keys<'a>(
    py: Python,
    keys: impl IntoIterator<Item = &'a (PyPathBuf, Serde<HgId>)>,
) -> PyResult<Vec<Key>> {
    keys.into_iter()
        .map(|(path, hgid)| to_key(py, path, hgid.0))
        .collect()
}

pub fn to_keys_generic<'a>(
    py: Python,
    keys: impl IntoIterator<Item = &'a (PyPathBuf, Serde<HgId>)>,
) -> PyResult<Vec<GenericKey>> {
    keys.into_iter()
        .map(|(path, hgid)| to_key_generic(py, path, hgid.0))
        .collect()
}

pub fn to_keys_with_parents<'a>(
    py: Python,
    keys: impl IntoIterator<Item = &'a (PyPathBuf, Serde<HgId>, Serde<HgId>, Serde<HgId>)>,
) -> PyResult<Vec<(Key, Parents)>> {
    keys.into_iter()
        .map(|(path, hgid, p1, p2)| to_key_with_parents(py, path, hgid.0, p1.0, p2.0))
        .collect()
}

pub fn to_trees_upload_items<'a>(
    py: Python,
    items: impl IntoIterator<Item = &'a (Serde<HgId>, Serde<HgId>, Serde<HgId>, PyBytes)>,
) -> PyResult<Vec<UploadTreeEntry>> {
    items
        .into_iter()
        .map(|(hgid, p1, p2, data)| to_trees_upload_item(py, hgid.0, p1.0, p2.0, data))
        .collect()
}

pub fn as_deltastore(py: Python, store: PyObject) -> PyResult<Arc<dyn HgIdMutableDeltaStore>> {
    Ok(store.extract::<mutabledeltastore>(py)?.extract_inner(py))
}

pub fn meta_to_dict(py: Python, meta: &ResponseMeta) -> PyResult<PyDict> {
    let dict = PyDict::new(py);
    dict.set_item(py, "version", format!("{:?}", &meta.version))?;
    dict.set_item(py, "status", meta.status.as_u16())?;
    dict.set_item(py, "server", &meta.server)?;
    dict.set_item(py, "request_id", &meta.request_id)?;
    dict.set_item(py, "tw_task_handle", &meta.tw_task_handle)?;
    dict.set_item(py, "tw_task_version", &meta.tw_task_version)?;
    dict.set_item(py, "tw_canary_id", &meta.tw_canary_id)?;
    dict.set_item(py, "server_load", meta.server_load)?;
    dict.set_item(py, "content_length", meta.content_length)?;
    dict.set_item(py, "content_encoding", &meta.content_encoding)?;
    Ok(dict)
}
