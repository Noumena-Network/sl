/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */

use std::collections::HashMap;

#[cfg(any(test, feature = "for-tests"))]
use quickcheck_arbitrary_derive::Arbitrary;
use serde_derive::Deserialize;
use serde_derive::Serialize;
use type_macros::auto_wire;
use types::Id20;

use crate::BonsaiChangesetId;
use crate::ServerError;

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct WorkspaceData {
    #[id(0)]
    pub name: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub version: u64,
    #[id(3)]
    pub archived: bool,
    #[id(4)]
    pub timestamp: i64,
    #[id(5)]
    pub owner: Option<String>,
    #[id(6)]
    pub created_at: Option<i64>,
    #[id(7)]
    pub lease_holder: Option<String>,
    #[id(8)]
    pub lease_expires_at: Option<i64>,
    #[id(9)]
    pub agent_id: Option<String>,
    #[id(10)]
    pub policy_labels: Option<Vec<String>>,
    #[id(11)]
    pub shared_actor_ids: Vec<String>,
    #[id(12)]
    pub snapshot_target: Option<BonsaiChangesetId>,
    #[id(13)]
    pub last_materialized_snapshot: Option<BonsaiChangesetId>,
    #[id(14)]
    pub last_materialized_at: Option<i64>,
    #[id(15)]
    pub last_materialized_by: Option<String>,
    #[id(16)]
    pub last_materialized_checkout_hostname: Option<String>,
    #[id(17)]
    pub last_materialized_checkout_unixname: Option<String>,
    #[id(18)]
    pub last_execution_snapshot: Option<BonsaiChangesetId>,
    #[id(19)]
    pub last_execution_kind: Option<String>,
    #[id(20)]
    pub last_execution_status: Option<String>,
    #[id(21)]
    pub last_execution_at: Option<i64>,
    #[id(22)]
    pub last_execution_by: Option<String>,
    #[id(23)]
    pub draft_lease_epoch: Option<u64>,
    #[id(24)]
    pub draft_current_view_id: Option<Vec<u8>>,
    #[id(25)]
    pub draft_current_operation_id: Option<Vec<u8>>,
    #[id(26)]
    pub draft_state_root: Option<String>,
    #[id(27)]
    pub draft_state_bundle: Option<Vec<u8>>,
    #[id(28)]
    pub materialization_checkout_hostname: Option<String>,
    #[id(29)]
    pub materialization_checkout_unixname: Option<String>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct CloudWorkspaceRequest {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct AllocateWorkspaceParams {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub lease_holder: Option<String>,
    #[id(3)]
    pub ttl_seconds: Option<u64>,
    #[id(4)]
    pub agent_id: Option<String>,
    #[id(5)]
    pub policy_labels: Option<Vec<String>>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct UpdateWorkspacePolicyParams {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub policy_labels: Option<Vec<String>>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct UpdateWorkspaceSnapshotParams {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub snapshot_target: Option<BonsaiChangesetId>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct UpdateWorkspaceMaterializationParams {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub materialized_snapshot: Option<BonsaiChangesetId>,
    #[id(3)]
    pub checkout_hostname: Option<String>,
    #[id(4)]
    pub checkout_unixname: Option<String>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct UpdateWorkspaceMaterializationIdentityParams {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub materialized_snapshot: Option<BonsaiChangesetId>,
    #[id(3)]
    pub checkout_hostname: Option<String>,
    #[id(4)]
    pub checkout_unixname: Option<String>,
    #[id(5)]
    pub materialization_checkout_hostname: Option<String>,
    #[id(6)]
    pub materialization_checkout_unixname: Option<String>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct UpdateWorkspaceExecutionParams {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub execution_snapshot: Option<BonsaiChangesetId>,
    #[id(3)]
    pub execution_kind: Option<String>,
    #[id(4)]
    pub execution_status: Option<String>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct UpdateWorkspaceDraftCursorParams {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub expected_draft_lease_epoch: Option<u64>,
    #[id(3)]
    pub expected_draft_current_view_id: Option<Vec<u8>>,
    #[id(4)]
    pub expected_draft_current_operation_id: Option<Vec<u8>>,
    #[id(5)]
    pub draft_lease_epoch: u64,
    #[id(6)]
    pub draft_current_view_id: Vec<u8>,
    #[id(7)]
    pub draft_current_operation_id: Vec<u8>,
    #[id(8)]
    pub draft_state_root: Option<String>,
    #[id(9)]
    pub draft_state_bundle: Option<Vec<u8>>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct CloudWorkspacesRequest {
    #[id(0)]
    pub prefix: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub available_only: Option<bool>,
    #[id(3)]
    pub agent_id: Option<String>,
    #[id(4)]
    pub policy_labels: Option<Vec<String>>,
    #[id(5)]
    pub snapshot_target: Option<String>,
    #[id(6)]
    pub materialized_snapshot: Option<String>,
    #[id(7)]
    pub execution_snapshot: Option<String>,
    #[id(8)]
    pub execution_kind: Option<String>,
    #[id(9)]
    pub execution_status: Option<String>,
    #[id(10)]
    pub checkout_hostname: Option<String>,
    #[id(11)]
    pub checkout_unixname: Option<String>,
    #[id(12)]
    pub shared_actor_ids: Option<Vec<String>>,
    #[id(13)]
    pub actor_id: Option<String>,
    #[id(14)]
    pub owned_only: Option<bool>,
    #[id(15)]
    pub materialization_checkout_hostname: Option<String>,
    #[id(16)]
    pub materialization_checkout_unixname: Option<String>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct CloudCheckoutLocationsRequest {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct CheckoutLocation {
    #[id(0)]
    pub hostname: String,
    #[id(1)]
    pub commit: Id20,
    #[id(2)]
    pub checkout_path: String,
    #[id(3)]
    pub shared_path: String,
    #[id(4)]
    pub timestamp: i64,
    #[id(5)]
    pub unixname: String,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct UpdateCheckoutLocationsParams {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub hostname: String,
    #[id(3)]
    pub commit: Id20,
    #[id(4)]
    pub checkout_path: String,
    #[id(5)]
    pub shared_path: String,
    #[id(6)]
    pub unixname: String,
}

#[auto_wire]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct CheckoutLocationsDataResponse {
    #[id(0)]
    #[no_default]
    pub data: Result<Vec<CheckoutLocation>, ServerError>,
}

#[auto_wire]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct UpdateCheckoutLocationsResponse {
    #[id(0)]
    #[no_default]
    pub data: Result<String, ServerError>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct WorkspaceSnapshot {
    #[id(0)]
    pub commit: BonsaiChangesetId,
    #[id(1)]
    pub bubble_id: Option<u64>,
    #[id(2)]
    pub created_at: Option<i64>,
    #[id(3)]
    pub bubble_expiration_timestamp: Option<i64>,
    #[id(4)]
    pub author: Option<String>,
    #[id(5)]
    pub labels: Vec<String>,
    #[id(6)]
    pub agent_id: Option<String>,
    #[id(7)]
    pub reason: Option<String>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct UpdateReferencesParams {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub version: u64,
    #[id(3)]
    pub removed_heads: Vec<Id20>,
    #[id(4)]
    pub new_heads: Vec<Id20>,
    #[id(5)]
    pub updated_bookmarks: HashMap<String, Id20>,
    #[id(6)]
    pub removed_bookmarks: Vec<String>,
    #[id(7)]
    pub updated_remote_bookmarks: Option<Vec<RemoteBookmark>>,
    #[id(8)]
    pub removed_remote_bookmarks: Option<Vec<RemoteBookmark>>,
    #[id(9)]
    pub new_snapshots: Vec<WorkspaceSnapshot>,
    #[id(10)]
    pub removed_snapshots: Vec<BonsaiChangesetId>,
    #[id(11)]
    pub client_info: Option<ClientInfo>,
    #[id(23)]
    pub lease_holder: Option<String>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct GetReferencesParams {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub version: u64,
    #[id(3)]
    pub client_info: Option<ClientInfo>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct ReferencesData {
    #[id(0)]
    pub version: u64,
    #[id(1)]
    pub heads: Option<Vec<Id20>>,
    #[id(2)]
    pub bookmarks: Option<HashMap<String, Id20>>,
    #[id(3)]
    pub heads_dates: Option<HashMap<Id20, i64>>,
    #[id(4)]
    pub remote_bookmarks: Option<Vec<RemoteBookmark>>,
    #[id(5)]
    pub snapshots: Option<Vec<WorkspaceSnapshot>>,
    #[id(6)]
    pub timestamp: Option<i64>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq, Hash)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct RemoteBookmark {
    #[id(0)]
    pub remote: String,
    #[id(1)]
    pub name: String,
    #[id(2)]
    pub node: Option<Id20>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct ClientInfo {
    #[id(0)]
    pub hostname: String,
    #[id(1)]
    pub reporoot: String,
    #[id(2)]
    pub version: u64,
}

#[auto_wire]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct ReferencesDataResponse {
    #[id(0)]
    #[no_default]
    pub data: Result<ReferencesData, ServerError>,
}

#[auto_wire]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct WorkspaceDataResponse {
    #[id(0)]
    #[no_default]
    pub data: Result<WorkspaceData, ServerError>,
}

#[auto_wire]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct WorkspacesDataResponse {
    #[id(0)]
    #[no_default]
    pub data: Result<Vec<WorkspaceData>, ServerError>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct GetSmartlogParams {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub flags: Vec<GetSmartlogFlag>,
}

#[auto_wire]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub enum GetSmartlogFlag {
    #[id(1)]
    SkipPublicCommitsMetadata,
    #[id(2)]
    AddRemoteBookmarks,
    #[id(3)]
    #[default] // Wire requires a default value, shouldn't be used
    AddAllBookmarks,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct SmartlogNode {
    #[id(0)]
    pub node: Id20,
    #[id(1)]
    pub phase: String,
    #[id(2)]
    pub author: String,
    #[id(3)]
    pub date: i64,
    #[id(4)]
    pub message: String,
    #[id(5)]
    pub parents: Vec<Id20>,
    #[id(6)]
    pub bookmarks: Vec<String>,
    #[id(7)]
    pub remote_bookmarks: Option<Vec<RemoteBookmark>>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct SmartlogData {
    #[id(0)]
    pub nodes: Vec<SmartlogNode>,
    #[id(1)]
    pub version: Option<i64>,
    #[id(2)]
    pub timestamp: Option<i64>,
}

#[auto_wire]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct SmartlogDataResponse {
    #[id(0)]
    #[no_default]
    pub data: Result<SmartlogData, ServerError>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct CloudShareWorkspaceRequest {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub shared_actor_id: Option<String>,
}

#[auto_wire]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct CloudShareWorkspaceResponse {
    #[id(0)]
    #[no_default]
    pub data: Result<WorkspaceSharingData, ServerError>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct CloudUnshareWorkspaceRequest {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub shared_actor_id: String,
}

#[auto_wire]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct CloudUnshareWorkspaceResponse {
    #[id(0)]
    #[no_default]
    pub data: Result<WorkspaceSharingData, ServerError>,
}

#[auto_wire]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct WorkspaceSharingData {
    #[id(0)]
    pub acl_name: String,
    #[id(1)]
    pub sharing_message: String,
}

#[auto_wire]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct UpdateArchiveParams {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub archived: bool,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct ClaimWorkspaceParams {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub lease_holder: String,
    #[id(3)]
    pub ttl_seconds: u64,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct ReleaseWorkspaceParams {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub lease_holder: String,
}

#[auto_wire]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct UpdateArchiveResponse {
    #[id(0)]
    #[no_default]
    pub data: Result<String, ServerError>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct RenameWorkspaceRequest {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub new_workspace: String,
}

#[auto_wire]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct RenameWorkspaceResponse {
    #[id(0)]
    #[no_default]
    pub data: Result<String, ServerError>,
}

#[auto_wire]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct GetSmartlogByVersionParams {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    #[no_default]
    pub filter: SmartlogFilter,
    #[id(3)]
    pub flags: Vec<GetSmartlogFlag>,
}

#[auto_wire]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub enum SmartlogFilter {
    #[id(1)]
    Version(i64),
    #[id(2)]
    Timestamp(i64),
}

// Wire requires a default value, shouldn't be used
impl Default for SmartlogFilter {
    fn default() -> Self {
        Self::Version(0)
    }
}

#[auto_wire]
#[derive(Clone, Default, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct HistoricalVersion {
    #[id(0)]
    pub version_number: i64,
    #[id(1)]
    pub timestamp: i64,
    #[id(2)]
    pub archived: Option<bool>,
    #[id(3)]
    pub lease_holder: Option<String>,
    #[id(4)]
    pub lease_expires_at: Option<i64>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct HistoricalVersionsData {
    #[id(0)]
    pub versions: Vec<HistoricalVersion>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct HistoricalVersionsParams {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
}

#[auto_wire]
#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct HistoricalVersionsResponse {
    #[id(0)]
    #[no_default]
    pub data: Result<HistoricalVersionsData, ServerError>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct RollbackWorkspaceRequest {
    #[id(0)]
    pub workspace: String,
    #[id(1)]
    pub reponame: String,
    #[id(2)]
    pub version: u64,
}

#[auto_wire]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct RollbackWorkspaceResponse {
    #[id(0)]
    #[no_default]
    pub data: Result<String, ServerError>,
}

#[auto_wire]
#[derive(Clone, Default, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[cfg_attr(any(test, feature = "for-tests"), derive(Arbitrary))]
pub struct OtherRepoWorkspacesRequest {
    #[id(0)]
    pub workspace: String,
}
