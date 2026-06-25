/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This software may be used and distributed according to the terms of the
 * GNU General Public License version 2.
 */

use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;

use anyhow::Context;
use anyhow::format_err;
use async_runtime::block_unless_interrupted;
use cpython::*;
use cpython_async::PyFuture;
use cpython_async::TStream;
use cpython_ext::ExtractInner;
use cpython_ext::PyPathBuf;
use cpython_ext::ResultPyErrExt;
use cpython_ext::convert::Serde;
use cpython_ext::error::Error as PyAnyhowError;
use dag_types::Location;
use edenapi::Response;
use edenapi::SaplingRemoteApi;
use edenapi::SaplingRemoteApiError;
use edenapi::Stats;
use edenapi::UploadLookupPolicy;
use edenapi_ext::calc_contentid;
use edenapi_types::AllocateWorkspaceParams;
use edenapi_types::AlterSnapshotRequest;
use edenapi_types::AlterSnapshotResponse;
use edenapi_types::AnyFileContentId;
use edenapi_types::AnyId;
use edenapi_types::BookmarkKind;
use edenapi_types::CheckoutLocationsDataResponse;
use edenapi_types::ClaimWorkspaceParams;
use edenapi_types::CloudCheckoutLocationsRequest;
use edenapi_types::CloudShareWorkspaceRequest;
use edenapi_types::CloudShareWorkspaceResponse;
use edenapi_types::CommitGraphEntry;
use edenapi_types::CommitGraphSegmentsEntry;
use edenapi_types::CommitHashLookupResponse;
use edenapi_types::CommitHashToLocationResponse;
use edenapi_types::CommitKnownResponse;
use edenapi_types::CommitLocationToHashRequest;
use edenapi_types::CommitLocationToHashResponse;
use edenapi_types::CommitRevlogData;
use edenapi_types::FileResponse;
use edenapi_types::GetReferencesParams;
use edenapi_types::GetSmartlogByVersionParams;
use edenapi_types::GetSmartlogParams;
use edenapi_types::HgChangesetContent;
use edenapi_types::HgFilenodeData;
use edenapi_types::HgMutationEntryContent;
use edenapi_types::HistoricalVersionsParams;
use edenapi_types::HistoricalVersionsResponse;
use edenapi_types::HistoryEntry;
use edenapi_types::IndexableId;
use edenapi_types::LandStackAsyncPollResponse;
use edenapi_types::LandStackAsyncTokenResponse;
use edenapi_types::LandStackResponse;
use edenapi_types::LookupResult;
use edenapi_types::PathHistoryRequestPaginationCursor;
use edenapi_types::PathHistoryResponse;
use edenapi_types::ReferencesDataResponse;
use edenapi_types::ReleaseWorkspaceParams;
use edenapi_types::RenameWorkspaceRequest;
use edenapi_types::RenameWorkspaceResponse;
use edenapi_types::RollbackWorkspaceRequest;
use edenapi_types::RollbackWorkspaceResponse;
use edenapi_types::SaplingRemoteApiServerError;
use edenapi_types::SaplingRemoteApiServerErrorKind;
use edenapi_types::SetBookmarkResponse;
use edenapi_types::TreeAttributes;
use edenapi_types::TreeAuxData;
use edenapi_types::TreeChildEntry;
use edenapi_types::TreeEntry;
use edenapi_types::UpdateArchiveParams;
use edenapi_types::UpdateArchiveResponse;
use edenapi_types::UpdateCheckoutLocationsParams;
use edenapi_types::UpdateCheckoutLocationsResponse;
use edenapi_types::UpdateReferencesParams;
use edenapi_types::UpdateWorkspacePolicyParams;
use edenapi_types::UpdateWorkspaceSnapshotParams;
use edenapi_types::UploadHgChangeset;
use edenapi_types::UploadToken;
use edenapi_types::WorkspaceDataResponse;
use edenapi_types::WorkspacesDataResponse;
use edenapi_types::bookmark::Freshness;
use edenapi_types::cloud::SmartlogDataResponse;
use edenapi_types::cloud::UpdateWorkspaceExecutionParams;
use edenapi_types::cloud::UpdateWorkspaceMaterializationParams;
use edenapi_types_generic::ContentId as GenericContentId;
use edenapi_types_generic::FileMetadata as GenericFileMetadata;
use edenapi_types_generic::SaplingRemoteApiServerError as GenericSaplingRemoteApiServerError;
use edenapi_types_generic::SaplingRemoteApiServerErrorKind as GenericSaplingRemoteApiServerErrorKind;
use edenapi_types_generic::TreeAuxData as GenericTreeAuxData;
use edenapi_types_generic::TreeChildDirectoryEntry as GenericTreeChildDirectoryEntry;
use edenapi_types_generic::TreeChildEntry as GenericTreeChildEntry;
use edenapi_types_generic::TreeChildFileEntry as GenericTreeChildFileEntry;
use edenapi_types_generic::TreeEntry as GenericTreeEntry;
use format_util::split_hg_file_metadata;
use futures::prelude::*;
use minibytes_generic::Bytes as GenericBytes;
use progress_model::ProgressBar;
use pyrevisionstore::filescmstore;
use revisionstore::HgIdDataStore;
use revisionstore::HgIdMutableDeltaStore;
use revisionstore::StoreKey;
use revisionstore::StoreResult;
use sha1::Digest;
use types::FetchContext;
use types::HgId;
use types_generic::Blake3 as GenericBlake3;
use types_generic::Sha1 as GenericSha1;
use types_generic::Sha256 as GenericSha256;

use crate::pytypes::PyStats;
use crate::stats::stats;
use crate::util::as_deltastore;
use crate::util::content_id_from_generic;
use crate::util::hgid_to_generic;
use crate::util::key_to_generic;
use crate::util::meta_to_dict;
use crate::util::parents_to_generic;
use crate::util::to_contentid;
use crate::util::to_keys;
use crate::util::to_keys_with_parents;
use crate::util::to_path;
use crate::util::to_trees_upload_items;
use ::edenapi_types as edenapi_types_generic;
use ::minibytes as minibytes_generic;
use ::types as types_generic;

/// Extension trait allowing SaplingRemoteAPI methods to be called from Python code.
///
/// One nice benefit of making this a trait instead of directly implementing
/// the methods inside a `py_class!` macro invocation is that tools like
/// `rustfmt` can still parse the code.
pub trait SaplingRemoteApiPyExt: SaplingRemoteApi {
    fn health_py(&self, py: Python) -> PyResult<PyDict> {
        let meta = block_unless_interrupted(self.health())
            .map_pyerr(py)?
            .map_pyerr(py)?;
        meta_to_dict(py, &meta)
    }

    fn files_py(
        &self,
        py: Python,
        keys: Vec<(PyPathBuf, Serde<HgId>)>,
    ) -> PyResult<TStream<anyhow::Result<Serde<FileResponse>>>> {
        let keys = to_keys(py, &keys)?;
        let entries = py
            .allow_threads(|| {
                block_unless_interrupted(async move {
                    let fctx = FetchContext::sapling_default();
                    self.files(fctx, keys).await
                })
            })
            .map_pyerr(py)?
            .map_pyerr(py)?
            .entries;
        Ok(entries.map_ok(Serde).map_err(Into::into).into())
    }

    fn history_py(
        &self,
        py: Python,
        keys: Vec<(PyPathBuf, Serde<HgId>)>,
        length: Option<u32>,
    ) -> PyResult<TStream<anyhow::Result<Serde<HistoryEntry>>>> {
        let keys = to_keys(py, &keys)?;
        let entries = py
            .allow_threads(|| block_unless_interrupted(self.history(keys, length)))
            .map_pyerr(py)?
            .map_pyerr(py)?
            .entries;
        Ok(entries.map_ok(Serde).map_err(Into::into).into())
    }

    fn path_history_py(
        &self,
        py: Python,
        commit: Serde<HgId>,
        paths: Vec<PyPathBuf>,
        limit: Option<u32>,
        cursor: Vec<Serde<PathHistoryRequestPaginationCursor>>,
    ) -> PyResult<TStream<anyhow::Result<Serde<PathHistoryResponse>>>> {
        let paths = paths
            .into_iter()
            .map(|path| to_path(py, &path).unwrap())
            .collect();
        let cursor = cursor.into_iter().map(|c| c.0).collect();

        let entries = py
            .allow_threads(|| {
                block_unless_interrupted(self.path_history(commit.0, paths, limit, cursor))
            })
            .map_pyerr(py)?
            .map_pyerr(py)?
            .entries;
        Ok(entries.map_ok(Serde).map_err(Into::into).into())
    }

    fn storetrees_py(
        &self,
        py: Python,
        store: PyObject,
        keys: Vec<(PyPathBuf, Serde<HgId>)>,
        attributes: Option<TreeAttributes>,
    ) -> PyResult<stats> {
        let keys = to_keys(py, &keys)?;
        let store = as_deltastore(py, store)?;

        let prog =
            ProgressBar::new_adhoc("Downloading trees over HTTP", keys.len() as u64, "trees");
        let prog = (*prog).clone();

        let stats = py
            .allow_threads(|| {
                block_unless_interrupted(async move {
                    let fctx = FetchContext::sapling_default();
                    let response = self.trees(fctx, keys, attributes).await?;
                    write_trees(response, store, prog).await
                })
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;

        stats::new(py, stats)
    }

    fn trees_py(
        &self,
        py: Python,
        keys: Vec<(PyPathBuf, Serde<HgId>)>,
        attributes: Option<TreeAttributes>,
    ) -> PyResult<(TStream<anyhow::Result<Serde<TreeEntry>>>, PyFuture)> {
        let keys = to_keys(py, &keys)?;
        let (trees, stats) = py
            .allow_threads(|| {
                block_unless_interrupted(async move {
                    let fctx = FetchContext::sapling_default();
                    let response = self.trees(fctx, keys, attributes).await?;
                    Ok::<_, SaplingRemoteApiError>((response.entries, response.stats))
                })
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;

        let trees_py = trees.map(|t| match t {
            Ok(Ok(t)) => Ok(Serde(t)),
            Ok(Err(e)) => Err(e.into()),
            Err(e) => Err(e.into()),
        });
        let stats_py = PyFuture::new(py, stats.map_ok(PyStats))?;
        Ok((trees_py.into(), stats_py))
    }

    fn commit_revlog_data_py(
        &self,
        py: Python,
        nodes: Vec<HgId>,
    ) -> PyResult<(TStream<anyhow::Result<Serde<CommitRevlogData>>>, PyFuture)> {
        let (commits, stats) = py
            .allow_threads(|| {
                block_unless_interrupted(async move {
                    let response = self.commit_revlog_data(nodes).await?;
                    let commits = response.entries;
                    let stats = response.stats;
                    Ok::<_, SaplingRemoteApiError>((commits, stats))
                })
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;

        let commits_py = commits.map_ok(Serde).map_err(Into::into);
        let stats_py = PyFuture::new(py, stats.map_ok(PyStats))?;
        Ok((commits_py.into(), stats_py))
    }

    #[tracing::instrument(skip_all)]
    fn bookmarks_py(
        &self,
        py: Python,
        bookmarks: Vec<String>,
        freshness: Option<Serde<Freshness>>,
    ) -> PyResult<PyDict> {
        let response = py
            .allow_threads(|| {
                block_unless_interrupted(self.bookmarks(bookmarks, freshness.map(|v| v.0)))
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;

        let bookmarks = PyDict::new(py);
        for entry in response {
            bookmarks.set_item(py, entry.bookmark, entry.hgid.map(|id| id.to_hex()))?;
        }
        Ok(bookmarks)
    }

    #[tracing::instrument(skip_all)]
    fn list_bookmark_patterns_py(
        &self,
        py: Python,
        patterns: Vec<String>,
        kinds: Vec<BookmarkKind>,
    ) -> PyResult<PyDict> {
        let response = py
            .allow_threads(|| {
                block_unless_interrupted(self.list_bookmark_patterns(patterns, kinds))
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;

        let bookmarks = PyDict::new(py);
        for entry in response {
            bookmarks.set_item(py, entry.bookmark, entry.hgid.map(|id| id.to_hex()))?;
        }
        Ok(bookmarks)
    }

    #[tracing::instrument(skip_all)]
    fn set_bookmark_py(
        &self,
        py: Python,
        bookmark: String,
        to: Option<HgId>,
        from: Option<HgId>,
        pushvars: HashMap<String, String>,
    ) -> PyResult<Serde<SetBookmarkResponse>> {
        let response = py
            .allow_threads(|| {
                block_unless_interrupted(async move {
                    let response = self.set_bookmark(bookmark, to, from, pushvars).await?;
                    Ok::<_, SaplingRemoteApiError>(response)
                })
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;

        Ok(Serde(response))
    }

    #[tracing::instrument(skip_all)]
    fn land_stack_py(
        &self,
        py: Python,
        bookmark: String,
        head: HgId,
        base: HgId,
        pushvars: HashMap<String, String>,
    ) -> PyResult<Serde<LandStackResponse>> {
        let response = py
            .allow_threads(|| {
                block_unless_interrupted(async move {
                    let response = self.land_stack(bookmark, head, base, pushvars).await?;
                    Ok::<_, SaplingRemoteApiError>(response)
                })
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;

        Ok(Serde(response))
    }

    #[tracing::instrument(skip_all)]
    fn land_stack_async_py(
        &self,
        py: Python,
        bookmark: String,
        head: HgId,
        base: HgId,
        pushvars: HashMap<String, String>,
    ) -> PyResult<Serde<LandStackAsyncTokenResponse>> {
        let response = py
            .allow_threads(|| {
                block_unless_interrupted(async move {
                    let response = self
                        .land_stack_async(bookmark, head, base, pushvars)
                        .await?;
                    Ok::<_, SaplingRemoteApiError>(response)
                })
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;

        Ok(Serde(response))
    }

    #[tracing::instrument(skip_all)]
    fn land_stack_async_poll_py(
        &self,
        py: Python,
        id: i64,
    ) -> PyResult<Serde<LandStackAsyncPollResponse>> {
        let response = py
            .allow_threads(|| {
                block_unless_interrupted(async move {
                    let response = self.land_stack_async_poll(id).await?;
                    Ok::<_, SaplingRemoteApiError>(response)
                })
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;

        Ok(Serde(response))
    }

    #[tracing::instrument(skip_all)]
    fn hash_lookup_py(
        &self,
        py: Python,
        hash_prefixes: Vec<String>,
    ) -> PyResult<Serde<Vec<CommitHashLookupResponse>>> {
        let items = py
            .allow_threads(|| block_unless_interrupted(self.hash_prefixes_lookup(hash_prefixes)))
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(items))
    }

    #[tracing::instrument(skip_all)]
    fn commit_location_to_hash_py(
        &self,
        py: Python,
        requests: Vec<(HgId, u64, u64)>,
    ) -> PyResult<Serde<Vec<CommitLocationToHashResponse>>> {
        let requests = requests
            .into_iter()
            .map(|(hgid, distance, count)| {
                let location = Location::new(hgid, distance);
                CommitLocationToHashRequest { location, count }
            })
            .collect();
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.commit_location_to_hash(requests)))
            .map_pyerr(py)?
            .map_pyerr(py)?;

        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn commit_hash_to_location_py(
        &self,
        py: Python,
        master_heads: Vec<HgId>,
        hgids: Vec<HgId>,
    ) -> PyResult<Serde<Vec<CommitHashToLocationResponse>>> {
        let responses = py
            .allow_threads(|| {
                block_unless_interrupted(self.commit_hash_to_location(master_heads, hgids))
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;

        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn commit_known_py(
        &self,
        py: Python,
        hgids: Vec<HgId>,
    ) -> PyResult<Serde<Vec<CommitKnownResponse>>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.commit_known(hgids)))
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn commit_graph_py(
        &self,
        py: Python,
        heads: Vec<HgId>,
        common: Vec<HgId>,
    ) -> PyResult<Serde<Vec<CommitGraphEntry>>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.commit_graph(heads, common)))
            .map_pyerr(py)?
            .map_pyerr(py)?;

        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn commit_graph_segments_py(
        &self,
        py: Python,
        heads: Vec<HgId>,
        common: Vec<HgId>,
    ) -> PyResult<Serde<Vec<CommitGraphSegmentsEntry>>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.commit_graph_segments(heads, common)))
            .map_pyerr(py)?
            .map_pyerr(py)?;

        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn lookup_file_contents(
        &self,
        py: Python,
        ids: Vec<PyBytes>,
    ) -> PyResult<Serde<Vec<(usize, UploadToken)>>> {
        self.lookup_py(
            py,
            ids.into_iter()
                .map(|id| {
                    AnyId::AnyFileContentId(AnyFileContentId::ContentId(to_contentid(py, &id)))
                })
                .collect(),
        )
    }

    #[tracing::instrument(skip_all)]
    fn lookup_commits(
        &self,
        py: Python,
        nodes: Vec<HgId>,
    ) -> PyResult<Serde<Vec<(usize, UploadToken)>>> {
        self.lookup_py(py, nodes.into_iter().map(AnyId::HgChangesetId).collect())
    }

    #[tracing::instrument(skip_all)]
    fn lookup_filenodes(
        &self,
        py: Python,
        ids: Vec<HgId>,
    ) -> PyResult<Serde<Vec<(usize, UploadToken)>>> {
        self.lookup_py(py, ids.into_iter().map(AnyId::HgFilenodeId).collect())
    }

    #[tracing::instrument(skip_all)]
    fn lookup_trees(
        &self,
        py: Python,
        ids: Vec<HgId>,
    ) -> PyResult<Serde<Vec<(usize, UploadToken)>>> {
        self.lookup_py(py, ids.into_iter().map(AnyId::HgTreeId).collect())
    }

    #[tracing::instrument(skip_all)]
    fn lookup_filenodes_and_trees(
        &self,
        py: Python,
        filenodes_ids: Vec<HgId>,
        trees_ids: Vec<HgId>,
    ) -> PyResult<Serde<Vec<(usize, UploadToken)>>> {
        self.lookup_py(
            py,
            filenodes_ids
                .into_iter()
                .map(AnyId::HgFilenodeId)
                .chain(trees_ids.into_iter().map(AnyId::HgTreeId))
                .collect(),
        )
    }

    fn lookup_py(&self, py: Python, ids: Vec<AnyId>) -> PyResult<Serde<Vec<(usize, UploadToken)>>> {
        let responses = py
            .allow_threads(|| {
                block_unless_interrupted(async move {
                    // Deduplicates input, keeping indexes
                    let indexable_ids: HashMap<IndexableId, Vec<usize>> = ids
                        .iter()
                        .cloned()
                        .map(|id| IndexableId {
                            id,
                            bubble_id: None,
                        })
                        .enumerate()
                        .fold(HashMap::new(), |mut map, (idx, id)| {
                            map.entry(id).or_default().push(idx);
                            map
                        });
                    self.lookup_batch(
                        indexable_ids.keys().map(|id| id.id.clone()).collect(),
                        None,
                        None,
                    )
                    .await
                    .map(|responses| {
                        responses
                            .into_iter()
                            .flat_map(|r| match r.result {
                                LookupResult::Present(token) => indexable_ids
                                    .get(&token.indexable_id())
                                    .cloned()
                                    .unwrap_or_default()
                                    .into_iter()
                                    .map(|idx| (idx, token.clone()))
                                    .collect(),
                                LookupResult::NotPresent(_) => vec![],
                            })
                            .collect()
                    })
                })
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    fn uploadfiles_py(
        &self,
        py: Python,
        store: filescmstore,
        keys: Vec<(
            PyPathBuf,   /* path */
            Serde<HgId>, /* hgid */
            Serde<HgId>, /* p1 */
            Serde<HgId>, /* p2 */
        )>,
        use_sha1: bool,
    ) -> PyResult<(TStream<anyhow::Result<Serde<UploadToken>>>, PyFuture)> {
        let keys = to_keys_with_parents(py, &keys)?;
        let store = store.extract_inner(py);

        let file_content_id = |data: &[u8]| -> AnyFileContentId {
            if use_sha1 {
                let mut hasher = sha1::Sha1::new();
                hasher.update(data);
                let hash: [u8; 20] = hasher.finalize().into();
                AnyFileContentId::Sha1(hash.into())
            } else {
                AnyFileContentId::ContentId(content_id_from_generic(calc_contentid(data)))
            }
        };

        // Preupload LFS blobs
        store
            .upload_lfs(
                &keys
                    .iter()
                    .map(|(key, _)| StoreKey::hgid(key_to_generic(key)))
                    .collect::<Vec<_>>(),
            )
            .map_pyerr(py)?;

        let (mut upload_data, filenodes_data): (Vec<_>, Vec<_>) = keys
            .into_iter()
            .map(|(key, parents)| {
                let content = store
                    .get(StoreKey::hgid(key_to_generic(&key)))
                    .map_pyerr(py)?;
                match content {
                    StoreResult::Found(raw_content) => {
                        let raw_content = raw_content.into();
                        let (raw_data, copy_from) = split_hg_file_metadata(&raw_content);
                        let content_id = file_content_id(&raw_data);
                        Ok((
                            (content_id, raw_data),
                            (key.hgid, content_id, parents, copy_from),
                        ))
                    }
                    _ => Err(SaplingRemoteApiError::Other(PyAnyhowError::msg(format!(
                        "failed to fetch file content for the key '{}'",
                        key,
                    ))))
                    .map_pyerr(py),
                }
            })
            // fail the entire operation if content is missing for some key (filenode) because this is unexpected
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .unzip();

        // Deduplicate upload data
        let mut uniques = HashSet::new();
        upload_data.retain(|(content_id, _)| uniques.insert(*content_id));

        let (responses, stats) = py
            .allow_threads(|| {
                block_unless_interrupted(async move {
                    let downcast_error = "incorrect upload token, failed to downcast 'token.data.id' to 'AnyId::AnyFileContentId::ContentId' type";
                    // upload file contents first, receiving upload tokens
                    let file_content_tokens = self
                        .process_files_upload(upload_data, None, None, UploadLookupPolicy::PerformLookup)
                        .await?
                        .entries
                        .try_collect::<Vec<_>>()
                        .await?
                        .into_iter()
                        .map(|token| {
                            let content_id = match token.data.id {
                                AnyId::AnyFileContentId(id) => id,
                                _ => {
                                    return Err(SaplingRemoteApiError::Other(
                                        PyAnyhowError::msg(downcast_error),
                                    ));
                                }
                            };
                            Ok((content_id, token))
                        })
                        .collect::<Result<HashMap<_, _>, _>>()?;

                    // build the list of HgFilenodeData for upload
                    let filenodes_data = filenodes_data.into_iter().map(|(node_id, content_id, parents, copy_from)| {
                        let file_content_upload_token = file_content_tokens
                            .get(&content_id)
                            .ok_or_else(|| {
                                SaplingRemoteApiError::Other(PyAnyhowError::msg(format!(
                                    "unexpected error: upload token is missing for ContentId({})",
                                    content_id,
                                )))
                            })?
                            .clone();
                        Ok(HgFilenodeData {
                            node_id,
                            parents,
                            file_content_upload_token,
                            metadata: copy_from.to_vec(),
                        })
                    }).collect::<Result<Vec<_>, SaplingRemoteApiError>>()?;

                    // upload hg filenodes
                    let response = self
                        .upload_filenodes_batch(filenodes_data)
                        .await?;

                    Ok::<_, SaplingRemoteApiError>((response.entries, response.stats))
                })
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;

        let responses_py = responses.map_ok(|r| Serde(r.token)).map_err(Into::into);
        let stats_py = PyFuture::new(py, stats.map_ok(PyStats))?;
        Ok((responses_py.into(), stats_py))
    }

    /// Upload trees
    fn uploadtrees_py(
        &self,
        py: Python,
        items: Vec<(
            Serde<HgId>, /* hgid */
            Serde<HgId>, /* p1 */
            Serde<HgId>, /* p2 */
            PyBytes,     /* data */
        )>,
    ) -> PyResult<(TStream<anyhow::Result<Serde<UploadToken>>>, PyFuture)> {
        let items = to_trees_upload_items(py, &items)?;
        let (responses, stats) = py
            .allow_threads(|| {
                block_unless_interrupted(async move {
                    let response = self.upload_trees_batch(items).await?;
                    Ok::<_, SaplingRemoteApiError>((response.entries, response.stats))
                })
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;

        let responses_py = responses.map_ok(|r| Serde(r.token)).map_err(Into::into);
        let stats_py = PyFuture::new(py, stats.map_ok(PyStats))?;
        Ok((responses_py.into(), stats_py))
    }

    /// Upload changesets
    /// This method sends a single request, batching should be done outside.
    fn uploadchangesets_py(
        &self,
        py: Python,
        changesets: Vec<(
            HgId,               /* hgid (node_id) */
            HgChangesetContent, /* changeset content */
        )>,
        mutations: Vec<Serde<HgMutationEntryContent>>,
    ) -> PyResult<(TStream<anyhow::Result<Serde<UploadToken>>>, PyFuture)> {
        let changesets = changesets
            .into_iter()
            .map(|(node_id, content)| UploadHgChangeset {
                node_id,
                changeset_content: content,
            })
            .collect();
        let mutations = mutations.into_iter().map(|m| m.0).collect();
        let (responses, stats) = py
            .allow_threads(|| {
                block_unless_interrupted(async move {
                    let response = self.upload_changesets(changesets, mutations).await?;
                    Ok::<_, SaplingRemoteApiError>((response.entries, response.stats))
                })
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;

        let responses_py = responses.map_ok(|r| Serde(r.token)).map_err(Into::into);
        let stats_py = PyFuture::new(py, stats.map_ok(PyStats))?;
        Ok((responses_py.into(), stats_py))
    }

    #[tracing::instrument(skip_all)]
    fn altersnapshot_py(
        &self,
        py: Python,
        data: Serde<AlterSnapshotRequest>,
    ) -> PyResult<Serde<AlterSnapshotResponse>> {
        py.allow_threads(|| {
            block_unless_interrupted(async move {
                let cs_id = data.0.cs_id;
                self.alter_snapshot(data.0)
                    .await
                    .with_context(|| format_err!("Failed to alter snapshot {}", cs_id))
            })
        })
        .map_pyerr(py)?
        .map_pyerr_foreign(py)
        .map(Serde)
    }

    fn downloadfiletomemory_py(&self, py: Python, token: Serde<UploadToken>) -> PyResult<PyBytes> {
        py.allow_threads(|| block_unless_interrupted(self.download_file(token.0)))
            .map_pyerr(py)?
            .map_pyerr(py)
            .map(|data| PyBytes::new(py, &data))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_workspace_py(
        &self,
        workspace: String,
        reponame: String,
        py: Python,
    ) -> PyResult<Serde<WorkspaceDataResponse>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.cloud_workspace(workspace, reponame)))
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_workspaces_py(
        &self,
        prefix: String,
        reponame: String,
        available_only: Option<bool>,
        agent_id: Option<String>,
        policy_labels: Option<Vec<String>>,
        shared_actor_ids: Option<Vec<String>>,
        snapshot_target: Option<String>,
        materialized_snapshot: Option<String>,
        checkout_hostname: Option<String>,
        checkout_unixname: Option<String>,
        execution_snapshot: Option<String>,
        execution_kind: Option<String>,
        execution_status: Option<String>,
        actor_id: Option<String>,
        owned_only: Option<bool>,
        py: Python,
    ) -> PyResult<Serde<WorkspacesDataResponse>> {
        let responses = py
            .allow_threads(|| {
                block_unless_interrupted(self.cloud_workspaces(
                    prefix,
                    reponame,
                    available_only,
                    agent_id,
                    policy_labels,
                    shared_actor_ids,
                    snapshot_target,
                    materialized_snapshot,
                    checkout_hostname,
                    checkout_unixname,
                    execution_snapshot,
                    execution_kind,
                    execution_status,
                    actor_id,
                    owned_only,
                ))
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_create_workspace_py(
        &self,
        workspace: String,
        reponame: String,
        py: Python,
    ) -> PyResult<Serde<WorkspaceDataResponse>> {
        let responses = py
            .allow_threads(|| {
                block_unless_interrupted(self.cloud_create_workspace(workspace, reponame))
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_allocate_workspace_py(
        &self,
        data: Serde<AllocateWorkspaceParams>,
        py: Python,
    ) -> PyResult<Serde<WorkspaceDataResponse>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.cloud_allocate_workspace(data.0)))
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_claim_workspace_py(
        &self,
        data: Serde<ClaimWorkspaceParams>,
        py: Python,
    ) -> PyResult<Serde<WorkspaceDataResponse>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.cloud_claim_workspace(data.0)))
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_release_workspace_py(
        &self,
        data: Serde<ReleaseWorkspaceParams>,
        py: Python,
    ) -> PyResult<Serde<WorkspaceDataResponse>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.cloud_release_workspace(data.0)))
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_update_workspace_policy_py(
        &self,
        data: Serde<UpdateWorkspacePolicyParams>,
        py: Python,
    ) -> PyResult<Serde<WorkspaceDataResponse>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.cloud_update_workspace_policy(data.0)))
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_update_workspace_snapshot_py(
        &self,
        data: Serde<UpdateWorkspaceSnapshotParams>,
        py: Python,
    ) -> PyResult<Serde<WorkspaceDataResponse>> {
        let responses = py
            .allow_threads(|| {
                block_unless_interrupted(self.cloud_update_workspace_snapshot(data.0))
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_update_workspace_materialization_py(
        &self,
        data: Serde<UpdateWorkspaceMaterializationParams>,
        py: Python,
    ) -> PyResult<Serde<WorkspaceDataResponse>> {
        let responses = py
            .allow_threads(|| {
                block_unless_interrupted(self.cloud_update_workspace_materialization(data.0))
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_update_workspace_execution_py(
        &self,
        data: Serde<UpdateWorkspaceExecutionParams>,
        py: Python,
    ) -> PyResult<Serde<WorkspaceDataResponse>> {
        let responses = py
            .allow_threads(|| {
                block_unless_interrupted(self.cloud_update_workspace_execution(data.0))
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_checkout_locations_py(
        &self,
        data: Serde<CloudCheckoutLocationsRequest>,
        py: Python,
    ) -> PyResult<Serde<CheckoutLocationsDataResponse>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.cloud_checkout_locations(data.0)))
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_references_py(
        &self,
        data: Serde<GetReferencesParams>,
        py: Python,
    ) -> PyResult<Serde<ReferencesDataResponse>> {
        py.allow_threads(|| block_unless_interrupted(self.cloud_references(data.0)))
            .map_pyerr(py)?
            .map_pyerr(py)
            .map(Serde)
    }

    #[tracing::instrument(skip_all)]
    fn cloud_update_references_py(
        &self,
        data: Serde<UpdateReferencesParams>,
        py: Python,
    ) -> PyResult<Serde<ReferencesDataResponse>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.cloud_update_references(data.0)))
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_update_checkout_locations_py(
        &self,
        data: Serde<UpdateCheckoutLocationsParams>,
        py: Python,
    ) -> PyResult<Serde<UpdateCheckoutLocationsResponse>> {
        let responses = py
            .allow_threads(|| {
                block_unless_interrupted(self.cloud_update_checkout_locations(data.0))
            })
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_smartlog_py(
        &self,
        data: Serde<GetSmartlogParams>,
        py: Python,
    ) -> PyResult<Serde<SmartlogDataResponse>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.cloud_smartlog(data.0)))
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_share_workspace_py(
        &self,
        data: Serde<CloudShareWorkspaceRequest>,
        py: Python,
    ) -> PyResult<Serde<CloudShareWorkspaceResponse>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.cloud_share_workspace(data.0)))
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_update_archive_py(
        &self,
        data: Serde<UpdateArchiveParams>,
        py: Python,
    ) -> PyResult<Serde<UpdateArchiveResponse>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.cloud_update_archive(data.0)))
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_rename_workspace_py(
        &self,
        data: Serde<RenameWorkspaceRequest>,
        py: Python,
    ) -> PyResult<Serde<RenameWorkspaceResponse>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.cloud_rename_workspace(data.0)))
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_smartlog_by_version_py(
        &self,
        data: Serde<GetSmartlogByVersionParams>,
        py: Python,
    ) -> PyResult<Serde<SmartlogDataResponse>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.cloud_smartlog_by_version(data.0)))
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_historical_versions_py(
        &self,
        data: Serde<HistoricalVersionsParams>,
        py: Python,
    ) -> PyResult<Serde<HistoricalVersionsResponse>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.cloud_historical_versions(data.0)))
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_rollback_workspace_py(
        &self,
        data: Serde<RollbackWorkspaceRequest>,
        py: Python,
    ) -> PyResult<Serde<RollbackWorkspaceResponse>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.cloud_rollback_workspace(data.0)))
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }

    #[tracing::instrument(skip_all)]
    fn cloud_other_repo_workspaces_py(
        &self,
        workspace: String,
        py: Python,
    ) -> PyResult<Serde<WorkspacesDataResponse>> {
        let responses = py
            .allow_threads(|| block_unless_interrupted(self.cloud_other_repo_workspaces(workspace)))
            .map_pyerr(py)?
            .map_pyerr(py)?;
        Ok(Serde(responses))
    }
}

impl<T: SaplingRemoteApi + ?Sized> SaplingRemoteApiPyExt for T {}

async fn write_trees(
    mut response: Response<Result<TreeEntry, SaplingRemoteApiServerError>>,
    store: Arc<dyn HgIdMutableDeltaStore>,
    prog: Arc<ProgressBar>,
) -> Result<Stats, SaplingRemoteApiError> {
    while let Some(Ok(entry)) = response.entries.try_next().await? {
        let entry = tree_entry_to_generic(&entry);
        store.add_tree(&entry)?;
        prog.increase_position(1);
    }
    response.stats.await
}

fn tree_entry_to_generic(entry: &TreeEntry) -> GenericTreeEntry {
    GenericTreeEntry {
        key: key_to_generic(&entry.key),
        data: entry
            .data
            .as_ref()
            .map(|data| GenericBytes::copy_from_slice(data.as_ref())),
        parents: entry.parents.map(parents_to_generic),
        children: entry.children.as_ref().map(|children| {
            children
                .iter()
                .map(|child| {
                    child
                        .as_ref()
                        .map(tree_child_entry_to_generic)
                        .map_err(server_error_to_generic)
                })
                .collect()
        }),
        tree_aux_data: entry.tree_aux_data.as_ref().map(tree_aux_data_to_generic),
        has_acl: entry.has_acl,
    }
}

fn tree_child_entry_to_generic(entry: &TreeChildEntry) -> GenericTreeChildEntry {
    match entry {
        TreeChildEntry::File(entry) => GenericTreeChildEntry::File(GenericTreeChildFileEntry {
            key: key_to_generic(&entry.key),
            file_metadata: entry.file_metadata.as_ref().map(file_metadata_to_generic),
        }),
        TreeChildEntry::Directory(entry) => {
            GenericTreeChildEntry::Directory(GenericTreeChildDirectoryEntry {
                key: key_to_generic(&entry.key),
                tree_aux_data: entry.tree_aux_data.as_ref().map(tree_aux_data_to_generic),
                has_acl: entry.has_acl,
            })
        }
    }
}

fn tree_aux_data_to_generic(data: &TreeAuxData) -> GenericTreeAuxData {
    GenericTreeAuxData {
        augmented_manifest_id: GenericBlake3::from_byte_array(
            data.augmented_manifest_id.into_byte_array(),
        ),
        augmented_manifest_size: data.augmented_manifest_size,
    }
}

fn file_metadata_to_generic(data: &edenapi_types::FileMetadata) -> GenericFileMetadata {
    GenericFileMetadata {
        content_id: GenericContentId::from_byte_array(data.content_id.into_byte_array()),
        size: data.size,
        content_sha1: GenericSha1::from_byte_array(data.content_sha1.into_byte_array()),
        content_sha256: GenericSha256::from_byte_array(data.content_sha256.into_byte_array()),
        content_blake3: GenericBlake3::from_byte_array(data.content_blake3.into_byte_array()),
        file_header_metadata: data
            .file_header_metadata
            .as_ref()
            .map(|data| GenericBytes::copy_from_slice(data.as_ref())),
    }
}

fn server_error_to_generic(
    error: &SaplingRemoteApiServerError,
) -> GenericSaplingRemoteApiServerError {
    GenericSaplingRemoteApiServerError {
        err: match &error.err {
            SaplingRemoteApiServerErrorKind::OpaqueError(message) => {
                GenericSaplingRemoteApiServerErrorKind::OpaqueError(message.clone())
            }
            SaplingRemoteApiServerErrorKind::RestrictedPathPermissionError {
                tree_id,
                request_acl,
            } => GenericSaplingRemoteApiServerErrorKind::RestrictedPathPermissionError {
                tree_id: hgid_to_generic(*tree_id),
                request_acl: request_acl.clone(),
            },
        },
        key: error.key.as_ref().map(key_to_generic),
    }
}
