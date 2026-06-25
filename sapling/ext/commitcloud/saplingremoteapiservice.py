# Copyright (c) Meta Platforms, Inc. and affiliates.
#
# This software may be used and distributed according to the terms of the
# GNU General Public License version 2.


import ast
import time

from bindings import clientinfo as clientinfomod

# Standard Library
from sapling import error

from . import baseservice, error as ccerror


class SaplingRemoteAPIService(baseservice.BaseService):
    """Remote commit-cloud service implemented using Sapling Remote API."""

    def __init__(self, ui, repo):
        self.ui = ui
        if repo is None:
            raise error.Abort(
                "Tried to start Sapling Remote API service with no repo object"
            )

        self.edenapi = repo.edenapiwithcapabilities(["commit-cloud"])

    def check(self):
        return True

    def getreferences(
        self,
        reponame,
        workspace,
        baseversion,
        clientinfo=None,
    ):
        self.ui.debug(
            "sending 'get_references' request on Sapling Remote API\n",
            component="commitcloud",
        )
        response = self.edenapi.cloudreferences(
            {
                "workspace": workspace,
                "reponame": reponame,
                "version": baseversion,
                "client_info": clientinfo,
            }
        )
        version = self._getversionfromdata(response)

        if version == 0:
            self.ui.debug(
                "'get_references' returns that workspace '%s' is not known by server\n"
                % workspace,
                component="commitcloud",
            )
            return self._makeemptyreferences(version)

        if version == baseversion:
            self.ui.debug(
                "'get_references' confirms the current version %s is the latest\n"
                % version,
                component="commitcloud",
            )
            return self._makeemptyreferences(version)

        self.ui.debug(
            "'get_references' returns version %s, current version %s\n"
            % (version, baseversion),
            component="commitcloud",
        )
        if "data" in response:
            response = response["data"]["Ok"]

        refs = self._castreferences(response)
        return self._makereferences(refs)

    def updatereferences(
        self,
        reponame,
        workspace,
        version,
        oldheads=None,
        newheads=None,
        oldbookmarks=None,
        newbookmarks=None,
        oldremotebookmarks=None,
        newremotebookmarks=None,
        oldsnapshots=None,
        newsnapshots=None,
        clientinfo=None,
        leaseholder=None,
        logopts={},
    ):
        self.ui.debug(
            "sending 'update_references' request on Sapling Remote API\n",
            component="commitcloud",
        )
        oldheads = oldheads or []
        newheads = newheads or []
        oldbookmarks = oldbookmarks or []
        newbookmarks = newbookmarks or {}
        oldremotebookmarks = oldremotebookmarks or []
        newremotebookmarks = newremotebookmarks or {}
        oldsnapshots = baseservice.snapshotcommits(oldsnapshots or [])
        newsnapshots = baseservice.normalizesnapshots(newsnapshots or [])

        # remove duplicates, must preserve order in the newheads list
        newheadsset = set(newheads)
        commonset = set([item for item in oldheads if item in newheadsset])

        newheads = [h for h in newheads if h not in commonset]
        oldheads = [h for h in oldheads if h not in commonset]

        client_correlator = clientinfomod.get_client_correlator().decode()
        client_entry_point = clientinfomod.get_client_entry_point().decode()
        self.ui.log(
            "commitcloud_updates",
            version=version,
            repo=reponame,
            workspace=workspace,
            oldheadcount=len(oldheads),
            newheadcount=len(newheads),
            oldbookmarkcount=len(oldbookmarks),
            newbookmarkcount=len(newbookmarks),
            oldremotebookmarkcount=len(oldremotebookmarks),
            newremotebookmarkcount=len(newremotebookmarks),
            oldsnapshotcount=len(oldsnapshots),
            newsnapshotcount=len(newsnapshots),
            client_correlator=client_correlator,
            client_entry_point=client_entry_point,
            **logopts,
        )

        # send request

        response = self.edenapi.cloudupdatereferences(
            {
                "version": version,
                "reponame": reponame,
                "workspace": workspace,
                "removed_heads": oldheads,
                "new_heads": newheads,
                "removed_bookmarks": oldbookmarks,
                "updated_bookmarks": newbookmarks,
                "removed_remote_bookmarks": self._makeremotebookmarks(
                    oldremotebookmarks
                ),
                "updated_remote_bookmarks": self._makeremotebookmarks(
                    newremotebookmarks
                ),
                "new_snapshots": newsnapshots,
                "removed_snapshots": oldsnapshots,
                "clientinfo": clientinfo,
                "lease_holder": leaseholder,
            }
        )
        newversion = self._getversionfromdata(response)

        self.ui.debug(
            "'update_references' accepted update, old version is %d, new version is %d\n"
            % (version, newversion),
            component="commitcloud",
        )

        return (
            True,
            self._makeemptyreferences(newversion),
        )

    def getsmartlog(self, reponame, workspace, repo, limit, flags=[]):
        self.ui.debug(
            "sending 'get_smartlog' request on SaplingRemoteAPI\n",
            component="commitcloud",
        )

        data = {
            "reponame": reponame,
            "workspace": workspace,
            "flags": self._map_legacy_flags(flags),
        }
        response = self.edenapi.cloudsmartlog(data)

        smartlog = self._getdatafromresponse(response)
        if limit != 0:
            cutoff = int(time.time()) - limit
            smartlog["nodes"] = list(
                filter(lambda x: x["date"] >= cutoff, smartlog["nodes"])
            )
        self.ui.debug(
            "'get_smartlog' returns %d entries\n" % len(smartlog["nodes"]),
            component="commitcloud",
        )

        smartlog["nodes"] = self._decode_smartlog_nodes(smartlog["nodes"])
        try:
            return self._makesmartloginfo(smartlog)
        except Exception as e:
            raise error.UnexpectedError(self.ui, e)

    def getsmartlogbyversion(
        self, reponame, workspace, repo, date, version, limit, flags=[]
    ):
        self.ui.debug(
            "sending 'get_old_smartlog' request on SaplingRemoteAPI\n",
            component="commitcloud",
        )
        if date:
            data = {
                "reponame": reponame,
                "workspace": workspace,
                "filter": {"Timestamp": date[0]},
                "flags": self._map_legacy_flags(flags),
            }
        else:
            data = {
                "reponame": reponame,
                "workspace": workspace,
                "filter": {"Version": int(version)},
                "flags": self._map_legacy_flags(flags),
            }

        response = self.edenapi.cloudsmartlogbyversion(data)

        smartlog = self._getdatafromresponse(response)
        if limit != 0:
            cutoff = smartlog["timestamp"] - limit
            smartlog["nodes"] = list(
                filter(lambda x: x["date"] >= cutoff, smartlog["nodes"])
            )

        smartlog["nodes"] = self._decode_smartlog_nodes(smartlog["nodes"])
        self.ui.debug(
            "'get_smartlog' returns %d entries\n" % len(smartlog["nodes"]),
            component="commitcloud",
        )

        try:
            return self._makesmartloginfo(smartlog)
        except Exception as e:
            raise error.UnexpectedError(self.ui, e)

    def getworkspaces(
        self,
        reponame,
        prefix,
        available_only=False,
        agent_id=None,
        policy_labels=None,
        shared_actor_ids=None,
        snapshot_target=None,
        materialized_snapshot=None,
        checkout_hostname=None,
        checkout_unixname=None,
        execution_snapshot=None,
        execution_kind=None,
        execution_status=None,
    ):
        """Fetch Commit Cloud workspaces for the given prefix"""
        self.ui.debug(
            "sending 'get_workspaces' request on Sapling Remote API\n",
            component="commitcloud",
        )

        response = self.edenapi.cloudworkspaces(
            prefix,
            reponame,
            available_only if available_only else None,
            agent_id,
            list(policy_labels or []),
            list(shared_actor_ids or []),
            snapshot_target,
            materialized_snapshot,
            checkout_hostname,
            checkout_unixname,
            execution_snapshot,
            execution_kind,
            execution_status,
        )
        # Put everything into "workspaces" key, so it's easier to parse in the client
        workspaces = {"workspaces": self._getdatafromresponse(response)}
        return self._makeworkspacesinfo(workspaces)

    def getotherrepoworkspaces(self, workspace):
        """Fetch Commit Cloud workspaces with the same name"""
        self.ui.debug(
            "sending 'get_other_repo_workspaces' request on Sapling Remote API\n",
            component="commitcloud",
        )

        response = self.edenapi.cloudotherrepoworkspaces(workspace)
        # Put everything into "workspaces" key, so it's easier to parse in the client
        workspaces = {"workspaces": self._getdatafromresponse(response)}
        return self._makeworkspacesinfo(workspaces)

    def getworkspace(self, reponame, workspacename):
        self.ui.debug(
            "sending 'get_workspace' request on Sapling Remote API\n",
            component="commitcloud",
        )
        response = self.edenapi.cloudworkspace(workspacename, reponame)
        return self._makeworkspaceinfo(response, reponame)

    def createworkspace(self, reponame, workspace):
        self.ui.debug(
            "sending 'create_workspace' request on Sapling Remote API\n",
            component="commitcloud",
        )
        response = self.edenapi.cloudcreateworkspace(workspace, reponame)
        return self._makeworkspaceinfo(response, reponame)

    def allocateworkspace(
        self,
        reponame,
        workspace,
        lease_holder=None,
        ttl_seconds=None,
        agent_id=None,
        policy_labels=None,
    ):
        self.ui.debug(
            "sending 'allocate_workspace' request on Sapling Remote API\n",
            component="commitcloud",
        )
        response = self.edenapi.cloudallocateworkspace(
            {
                "workspace": workspace,
                "reponame": reponame,
                "lease_holder": lease_holder,
                "ttl_seconds": int(ttl_seconds) if ttl_seconds is not None else None,
                "agent_id": agent_id,
                "policy_labels": list(policy_labels or []),
            }
        )
        return self._makeworkspaceinfo(response, reponame)

    def claimworkspace(self, reponame, workspace, lease_holder, ttl_seconds):
        self.ui.debug(
            "sending 'claim_workspace' request on Sapling Remote API\n",
            component="commitcloud",
        )
        response = self.edenapi.cloudclaimworkspace(
            {
                "reponame": reponame,
                "workspace": workspace,
                "lease_holder": lease_holder,
                "ttl_seconds": int(ttl_seconds),
            }
        )
        return self._makeworkspaceinfo(response, reponame)

    def releaseworkspace(self, reponame, workspace, lease_holder):
        self.ui.debug(
            "sending 'release_workspace' request on Sapling Remote API\n",
            component="commitcloud",
        )
        response = self.edenapi.cloudreleaseworkspace(
            {
                "reponame": reponame,
                "workspace": workspace,
                "lease_holder": lease_holder,
            }
        )
        return self._makeworkspaceinfo(response, reponame)

    def updateworkspacepolicy(self, reponame, workspace, policy_labels):
        self.ui.debug(
            "sending 'update_workspace_policy' request on Sapling Remote API\n",
            component="commitcloud",
        )
        response = self.edenapi.cloudupdateworkspacepolicy(
            {
                "reponame": reponame,
                "workspace": workspace,
                "policy_labels": list(policy_labels or []),
            }
        )
        return self._makeworkspaceinfo(response, reponame)

    def updateworkspacesnapshot(self, reponame, workspace, snapshot_target):
        self.ui.debug(
            "sending 'update_workspace_snapshot' request on Sapling Remote API\n",
            component="commitcloud",
        )
        response = self.edenapi.cloudupdateworkspacesnapshot(
            {
                "reponame": reponame,
                "workspace": workspace,
                "snapshot_target": snapshot_target,
            }
        )
        return self._makeworkspaceinfo(response, reponame)

    def updateworkspacematerialization(
        self,
        reponame,
        workspace,
        materialized_snapshot,
        checkout_hostname=None,
        checkout_unixname=None,
    ):
        self.ui.debug(
            "sending 'update_workspace_materialization' request on Sapling Remote API\n",
            component="commitcloud",
        )
        request = {
            "reponame": reponame,
            "workspace": workspace,
            "materialized_snapshot": materialized_snapshot,
            "checkout_hostname": checkout_hostname,
            "checkout_unixname": checkout_unixname,
        }
        updatewithidentity = getattr(
            self.edenapi, "cloudupdateworkspacematerializationwithidentity", None
        )
        if updatewithidentity is not None:
            request["materialization_checkout_hostname"] = checkout_hostname
            request["materialization_checkout_unixname"] = checkout_unixname
            response = updatewithidentity(request)
        else:
            response = self.edenapi.cloudupdateworkspacematerialization(request)
        return self._makeworkspaceinfo(response, reponame)

    def updateworkspaceexecution(
        self,
        reponame,
        workspace,
        execution_snapshot,
        execution_kind,
        execution_status,
    ):
        self.ui.debug(
            "sending 'update_workspace_execution' request on Sapling Remote API\n",
            component="commitcloud",
        )
        response = self.edenapi.cloudupdateworkspaceexecution(
            {
                "reponame": reponame,
                "workspace": workspace,
                "execution_snapshot": execution_snapshot,
                "execution_kind": execution_kind,
                "execution_status": execution_status,
            }
        )
        return self._makeworkspaceinfo(response, reponame)

    def updateworkspacedraftcursor(
        self,
        reponame,
        workspace,
        expected_draft_lease_epoch,
        expected_draft_current_view_id,
        expected_draft_current_operation_id,
        draft_lease_epoch,
        draft_current_view_id,
        draft_current_operation_id,
        draft_state_root=None,
        draft_state_bundle=None,
    ):
        self.ui.debug(
            "sending 'update_workspace_draft_cursor' request on Sapling Remote API\n",
            component="commitcloud",
        )
        response = self.edenapi.cloudupdateworkspacedraftcursor(
            {
                "reponame": reponame,
                "workspace": workspace,
                "expected_draft_lease_epoch": expected_draft_lease_epoch,
                "expected_draft_current_view_id": expected_draft_current_view_id,
                "expected_draft_current_operation_id": expected_draft_current_operation_id,
                "draft_lease_epoch": draft_lease_epoch,
                "draft_current_view_id": draft_current_view_id,
                "draft_current_operation_id": draft_current_operation_id,
                "draft_state_root": draft_state_root,
                "draft_state_bundle": draft_state_bundle,
            }
        )
        return self._makeworkspaceinfo(response, reponame)

    def updateworkspacearchive(self, reponame, workspace, archived):
        """Archive or Restore the given workspace"""
        self.ui.debug(
            "sending 'update_workspace_archive' request on SaplingRemoteAPI\n",
            component="commitcloud",
        )

        data = {"reponame": reponame, "workspace": workspace, "archived": archived}
        self.edenapi.cloudupdatearchive(data)

    def renameworkspace(self, reponame, workspace, new_workspace):
        """Rename the given workspace"""
        self.ui.debug(
            "sending 'rename_workspace' request on SaplingRemoteAPI\n",
            component="commitcloud",
        )

        data = {
            "reponame": reponame,
            "workspace": workspace,
            "new_workspace": new_workspace,
        }
        self._getdatafromresponse(self.edenapi.cloudrenameworkspace(data))

    def shareworkspace(self, reponame, workspace, shared_actor_id=None):
        """Enable sharing for the given workspace"""
        self.ui.debug(
            "sending 'share_workspace' request through Sapling Remote API\n",
            component="commitcloud",
        )
        data = {
            "reponame": reponame,
            "workspace": workspace,
        }
        if shared_actor_id is not None:
            data["shared_actor_id"] = shared_actor_id
        response = self.edenapi.cloudshareworkspace(data)
        return self._getdatafromresponse(response)

    def unshareworkspace(self, reponame, workspace, shared_actor_id):
        """Disable sharing for the given workspace and actor."""
        self.ui.debug(
            "sending 'unshare_workspace' request through Sapling Remote API\n",
            component="commitcloud",
        )
        data = {
            "reponame": reponame,
            "workspace": workspace,
            "shared_actor_id": shared_actor_id,
        }
        response = self.edenapi.cloudunshareworkspace(data)
        return self._getdatafromresponse(response)

    def _makeworkspaceinfo(self, response, reponame):
        if "data" in response:
            if "Ok" in response["data"]:
                response = response["data"]["Ok"]
            else:
                self._raiseerrorfromresponse(response)

        snapshot_target = response.get("snapshot_target")
        if hasattr(snapshot_target, "hex"):
            snapshot_target = snapshot_target.hex()
        last_materialized_snapshot = response.get("last_materialized_snapshot")
        if hasattr(last_materialized_snapshot, "hex"):
            last_materialized_snapshot = last_materialized_snapshot.hex()
        last_materialized_checkout_hostname = response.get(
            "last_materialized_checkout_hostname"
        )
        last_materialized_checkout_unixname = response.get(
            "last_materialized_checkout_unixname"
        )
        materialization_checkout_hostname = response.get(
            "materialization_checkout_hostname"
        )
        materialization_checkout_unixname = response.get(
            "materialization_checkout_unixname"
        )
        last_execution_snapshot = response.get("last_execution_snapshot")
        if hasattr(last_execution_snapshot, "hex"):
            last_execution_snapshot = last_execution_snapshot.hex()
        draft_current_view_id = response.get("draft_current_view_id")
        if hasattr(draft_current_view_id, "hex"):
            draft_current_view_id = draft_current_view_id.hex()
        draft_current_operation_id = response.get("draft_current_operation_id")
        if hasattr(draft_current_operation_id, "hex"):
            draft_current_operation_id = draft_current_operation_id.hex()

        return baseservice.WorkspaceInfo(
            name=response["name"],
            reponame=reponame,
            archived=bool(response["archived"]),
            version=int(response["version"]),
            owner=response.get("owner"),
            created_at=response.get("created_at"),
            lease_holder=response.get("lease_holder"),
            lease_expires_at=response.get("lease_expires_at"),
            agent_id=response.get("agent_id"),
            policy_labels=tuple(response.get("policy_labels") or ()),
            shared_actor_ids=tuple(response.get("shared_actor_ids") or ()),
            draft_lease_epoch=response.get("draft_lease_epoch"),
            draft_current_view_id=draft_current_view_id,
            draft_current_operation_id=draft_current_operation_id,
            draft_state_root=response.get("draft_state_root"),
            draft_state_bundle=response.get("draft_state_bundle"),
            snapshot_target=snapshot_target,
            last_materialized_snapshot=last_materialized_snapshot,
            last_materialized_at=response.get("last_materialized_at"),
            last_materialized_by=response.get("last_materialized_by"),
            last_materialized_checkout_hostname=last_materialized_checkout_hostname,
            last_materialized_checkout_unixname=last_materialized_checkout_unixname,
            materialization_checkout_hostname=materialization_checkout_hostname,
            materialization_checkout_unixname=materialization_checkout_unixname,
            last_execution_snapshot=last_execution_snapshot,
            last_execution_kind=response.get("last_execution_kind"),
            last_execution_status=response.get("last_execution_status"),
            last_execution_at=response.get("last_execution_at"),
            last_execution_by=response.get("last_execution_by"),
        )

    def rollbackworkspace(self, reponame, workspace, version):
        """Rollback the given workspace to a specific version"""
        self.ui.debug("sending 'rollback_workspace' request\n", component="commitcloud")

        data = {
            "reponame": reponame,
            "workspace": workspace,
            "version": version,
        }
        self.edenapi.cloudrollbackworkspace(data)

    def gethistoricalversions(self, reponame, workspace):
        self.ui.debug(
            "sending 'get_historical_versions' request on SaplingRemoteAPI\n",
            component="commitcloud",
        )

        data = {"reponame": reponame, "workspace": workspace}

        response = self.edenapi.cloudhistoricalversions(data)
        versions = self._getdatafromresponse(response)["versions"]

        self.ui.debug(
            "'get_historical_versions' returns %d entries\n" % len(versions),
            component="commitcloud",
        )

        return versions

    def cleanupworkspace(self, reponame, workspace):
        """Cleanup unnecessary remote bookmarks from the given workspace"""
        raise error.Abort(
            "Unsupported operation"
        )  # TODO(lmvasquezg): Implement this or fully deprecate

    def updatecheckoutlocations(
        self, reponame, workspace, hostname, commit, checkoutpath, sharedpath, unixname
    ):
        self.ui.debug(
            "sending 'update_checkout_locations' request on Sapling Remote API\n",
            component="commitcloud",
        )
        data = {
            "reponame": reponame,
            "workspace": workspace,
            "hostname": hostname,
            "commit": commit,
            "checkout_path": str(checkoutpath),
            "shared_path": str(sharedpath),
            "unixname": unixname,
        }
        self._getdatafromresponse(self.edenapi.cloudupdatecheckoutlocations(data))

    def getcheckoutlocations(self, reponame, workspace):
        self.ui.debug(
            "sending 'checkout_locations' request on Sapling Remote API\n",
            component="commitcloud",
        )
        data = {
            "reponame": reponame,
            "workspace": workspace,
        }
        response = self.edenapi.cloudcheckoutlocations(data)
        return baseservice.normalizecheckoutlocations(self._getdatafromresponse(response))

    def _castreferences(self, refs):
        """
        1. Create list of heads from head_dates data. Server may omit heads to reduce data transmission.
        2. The server returns changeset ids as hex encoded bytes, but we need them as str, so we convert them here.
        """
        if not refs.get("heads") and refs.get("head_dates"):
            refs["heads"] = refs.get("head_dates", {}).keys()

        local_bookmarks = dict(
            map(lambda item: (item[0], item[1].hex()), refs.get("bookmarks", {}).items())
        )
        heads_dates = dict(
            map(lambda item: (item[0].hex(), item[1]), refs.get("heads_dates", {}).items())
        )
        heads = list(map(lambda item: item.hex(), refs.get("heads", [])))
        snapshots = []
        for snapshot in refs.get("snapshots", []):
            if hasattr(snapshot, "hex"):
                snapshot = {"commit": snapshot.hex()}
            elif isinstance(snapshot, dict):
                snapshot = dict(snapshot)
                commit = snapshot.get("commit")
                if hasattr(commit, "hex"):
                    snapshot["commit"] = commit.hex()
            elif hasattr(snapshot, "commit"):
                snapshot = {
                    "commit": snapshot.commit.hex()
                    if hasattr(snapshot.commit, "hex")
                    else snapshot.commit,
                    "bubble_id": getattr(snapshot, "bubble_id", None),
                    "created_at": getattr(snapshot, "created_at", None),
                    "bubble_expiration_timestamp": getattr(
                        snapshot, "bubble_expiration_timestamp", None
                    ),
                    "author": getattr(snapshot, "author", None),
                    "labels": getattr(snapshot, "labels", None),
                    "agent_id": getattr(snapshot, "agent_id", None),
                    "reason": getattr(snapshot, "reason", None),
                }
            snapshots.append(snapshot)
        remote_bookmarks = []
        for remote_bookmark in refs.get("remote_bookmarks", []):
            if remote_bookmark["node"] is not None:
                remote_bookmark["node"] = remote_bookmark["node"].hex()
            remote_bookmarks.append(remote_bookmark)

        refs["remote_bookmarks"] = remote_bookmarks
        refs["bookmarks"] = local_bookmarks
        refs["head_dates"] = heads_dates
        refs["snapshots"] = baseservice.normalizesnapshots(snapshots)
        refs["heads"] = heads
        return refs

    def _getversionfromdata(self, response):
        if "data" in response:
            if "Ok" in response["data"]:
                version = response["data"]["Ok"]["version"]
            else:
                self._raiseerrorfromresponse(response)
        else:
            version = response["version"]
        return version

    def _getdatafromresponse(self, response):
        if "data" in response:
            if "Ok" in response["data"]:
                return response["data"]["Ok"]
            else:
                self._raiseerrorfromresponse(response)

        raise error.Abort("No data received from server")

    def _raiseerrorfromresponse(self, response):
        message = response["data"]["Err"]["message"]
        normalized = self._normalizeerrormessage(message)
        if normalized != message:
            raise ccerror.BadRequestError(self.ui, normalized)
        raise error.Abort(message)

    @staticmethod
    def _normalizeerrormessage(message):
        prefix = "InvalidRequest("
        if message.startswith(prefix) and message.endswith(")"):
            raw = message[len(prefix) : -1].strip()
            try:
                parsed = ast.literal_eval(raw)
            except Exception:
                return message
            if isinstance(parsed, str):
                return parsed
        return message

    def _map_legacy_flags(self, strings):
        mapping = {
            "ADD_REMOTE_BOOKMARKS": "AddRemoteBookmarks",
            "ADD_ALL_BOOKMARKS": "AddAllBookmarks",
            "SKIP_PUBLIC_COMMITS_METADATA": "SkipPublicCommitsMetadata",
        }
        return [mapping[s] for s in strings]

    def _decode_smartlog_nodes(self, nodes):
        for nodeinfo in nodes:
            nodeinfo["node"] = nodeinfo["node"].hex()
            nodeinfo["parents"] = list(map(lambda x: x.hex(), nodeinfo["parents"]))
            if nodeinfo["remote_bookmarks"] is not None:
                for bookmark in nodeinfo["remote_bookmarks"]:
                    bookmark["node"] = bookmark["node"].hex()
        return nodes
