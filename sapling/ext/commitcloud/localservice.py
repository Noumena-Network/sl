# Copyright (c) Meta Platforms, Inc. and affiliates.
#
# This software may be used and distributed according to the terms of the
# GNU General Public License version 2.


# Standard Library
import os
import time

from sapling import error, json
from sapling.i18n import _

from . import baseservice, error as ccerror, workspace as ccworkspace


def _workspaceownerfromname(workspacename):
    parts = workspacename.split("/", 2)
    if len(parts) == 3:
        return parts[1]
    return None


def _workspaceinfo(base=None, **kwargs):
    data = base._asdict() if base is not None else {}
    data.update(kwargs)
    if data.get("owner") is None:
        data["owner"] = _workspaceownerfromname(data.get("name") or "")
    if data.get("created_at") is None:
        data["created_at"] = int(time.time())
    return baseservice.WorkspaceInfo(**data)


class LocalService(baseservice.BaseService):
    """Local commit-cloud service implemented using files on disk.

    There is no locking, so this is suitable only for use in unit tests.
    """

    def __init__(self, ui):
        self._ui = ui
        self.path = ui.config("commitcloud", "servicelocation")
        if not self.path or not os.path.isdir(self.path):
            msg = "Invalid commitcloud.servicelocation: %s" % self.path
            raise error.Abort(msg)

    def _workspacefilename(self, prefix, workspacename):
        if workspacename == ccworkspace.defaultworkspace(self._ui):
            return prefix
        else:
            return prefix + "".join(x for x in workspacename if x.isalnum())

    def _workspaceowner(self, workspacename):
        return _workspaceownerfromname(workspacename)

    def _load(self, workspace):
        filename = os.path.join(
            self.path, self._workspacefilename("commitcloudservicedb", workspace)
        )
        if os.path.exists(filename):
            with open(filename, "rb") as f:
                data = json.load(f)
                data["snapshots"] = baseservice.normalizesnapshots(
                    data.get("snapshots", [])
                )
                return data
        else:
            return {
                "version": 0,
                "heads": [],
                "bookmarks": {},
                "remote_bookmarks": [],
                "snapshots": [],
            }

    def _save(self, data, workspace):
        filename = os.path.join(
            self.path, self._workspacefilename("commitcloudservicedb", workspace)
        )
        with open(filename, "wb") as f:
            f.write(json.dumps(data).encode())

    def _injectheaddates(self, data, workspace):
        """inject a head_dates field into the data"""
        data["head_dates"] = {}
        heads = set(data["heads"])
        filename = os.path.join(
            self.path, self._workspacefilename("nodedata", workspace)
        )
        if os.path.exists(filename):
            with open(filename, "rb") as f:
                nodes = json.load(f)
                for node in nodes:
                    if node["node"] in heads:
                        data["head_dates"][node["node"]] = node["date"][0]
        return data

    def check(self):
        return True

    def getreferences(
        self,
        reponame,
        workspace,
        baseversion,
        clientinfo=None,
    ):
        data = self._load(workspace)
        version = data["version"]
        if version == baseversion:
            self._ui.debug(
                "commitcloud local service: "
                "get_references for current version %s\n" % version
            )
            return self._makeemptyreferences(version)
        else:
            if baseversion > version:
                raise error.Abort(
                    _(
                        "'get_references' failed, the workspace has been renamed or client has an invalid state"
                    )
                )
            self._ui.debug(
                "commitcloud local service: "
                "get_references for versions from %s to %s\n" % (baseversion, version)
            )
            data = self._injectheaddates(data, workspace)
            return self._makereferences(data)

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
        data = self._load(workspace)
        if version != data["version"]:
            return False, self._makereferences(data)

        found = self.getworkspace(reponame, workspace)
        now = int(time.time())
        if (
            found
            and found.lease_holder
            and found.lease_expires_at
            and int(found.lease_expires_at) > now
            and found.lease_holder != leaseholder
        ):
            raise error.Abort(
                _("workspace %s is leased by %s") % (workspace, found.lease_holder)
            )

        oldheads = set(oldheads or [])
        newheads = newheads or []
        oldbookmarks = set(oldbookmarks or [])
        newbookmarks = newbookmarks or {}
        oldremotebookmarks = set(oldremotebookmarks or [])
        newremotebookmarks = newremotebookmarks or {}
        oldsnapshots = set(baseservice.snapshotcommits(oldsnapshots))
        newsnapshots = baseservice.normalizesnapshots(newsnapshots or [])

        heads = [head for head in data["heads"] if head not in oldheads]
        heads.extend(newheads)
        bookmarks = {
            name: node
            for name, node in data["bookmarks"].items()
            if name not in oldbookmarks
        }
        bookmarks.update(newbookmarks)
        remotebookmarks = {
            name: node
            for name, node in self._decoderemotebookmarks(
                data.get("remote_bookmarks", [])
            ).items()
            if name not in oldremotebookmarks
        }
        remotebookmarks.update(newremotebookmarks)
        snapshots = [
            snapshot
            for snapshot in baseservice.normalizesnapshots(data.get("snapshots", []))
            if baseservice.snapshotcommit(snapshot) not in oldsnapshots
        ]
        snapshots = baseservice.mergesnapshots(snapshots, newsnapshots)

        newversion = data["version"] + 1
        data["version"] = newversion
        data["heads"] = heads
        data["bookmarks"] = bookmarks
        data["remote_bookmarks"] = self._makeremotebookmarks(remotebookmarks)
        data["snapshots"] = snapshots
        self._ui.debug(
            "commitcloud local service: "
            "update_references to %s (%s heads, %s bookmarks, %s remote bookmarks, %s snapshots)\n"
            % (
                newversion,
                len(data["heads"]),
                len(data["bookmarks"]),
                len(data["remote_bookmarks"]),
                len(data["snapshots"]),
            )
        )
        self._save(data, workspace)
        allworkspaces = [
            winfo
            for winfo in self.getworkspaces(reponame, None)
            if winfo.name != workspace
        ]
        current = self.getworkspace(reponame, workspace)
        allworkspaces.append(
            _workspaceinfo(
                current,
                name=workspace,
                archived=False,
                version=newversion,
                reponame=reponame,
            )
        )
        self._saveworkspaces(allworkspaces)
        return (
            True,
            self._makeemptyreferences(newversion),
        )

    def getsmartlog(self, reponame, workspace, repo, limit, flags=[]):
        filename = os.path.join(
            self.path, self._workspacefilename("usersmartlogdata", workspace)
        )
        if not os.path.exists(filename):
            return None
        try:
            with open(filename, "rb") as f:
                data = json.load(f)
                return self._makesmartloginfo(data["smartlog"])
        except Exception as e:
            raise ccerror.UnexpectedError(self._ui, e)

    def getsmartlogbyversion(
        self, reponame, workspace, repo, date, version, limit, flags=[]
    ):
        filename = os.path.join(
            self.path, self._workspacefilename("usersmartlogbyversiondata", workspace)
        )
        if not os.path.exists(filename):
            return None
        try:
            with open(filename, "rb") as f:
                data = json.load(f)
                data = data["smartlog"]
                data["version"] = 42
                data["timestamp"] = 1562690787
                return self._makesmartloginfo(data)
        except Exception as e:
            raise ccerror.UnexpectedError(self._ui, e)

    def updatecheckoutlocations(
        self, reponame, workspace, hostname, commit, checkoutpath, sharedpath, unixname
    ):
        data = {
            "repo_name": reponame,
            "workspace": workspace,
            "hostname": hostname,
            "commit": commit,
            "checkout_path": checkoutpath,
            "shared_path": sharedpath,
            "unixname": unixname,
        }
        filename = os.path.join(
            self.path, self._workspacefilename("checkoutlocations", workspace)
        )
        with open(filename, "w+") as f:
            json.dump(data, f)

    def getcheckoutlocations(self, reponame, workspace):
        filename = os.path.join(
            self.path, self._workspacefilename("checkoutlocations", workspace)
        )
        if not os.path.exists(filename):
            return []
        with open(filename, "rb") as f:
            data = json.load(f)
        if isinstance(data, dict):
            data = [data]
        return baseservice.normalizecheckoutlocations(data)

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
        if prefix is None:
            prefix = ""
        policy_labels = tuple(label.strip() for label in (policy_labels or []) if label.strip())
        shared_actor_ids = tuple(actor.strip() for actor in (shared_actor_ids or []) if actor.strip())
        snapshot_target = snapshot_target.strip() if snapshot_target else None
        materialized_snapshot = (
            materialized_snapshot.strip() if materialized_snapshot else None
        )
        checkout_hostname = checkout_hostname.strip() if checkout_hostname else None
        checkout_unixname = checkout_unixname.strip() if checkout_unixname else None
        execution_snapshot = execution_snapshot.strip() if execution_snapshot else None
        execution_kind = execution_kind.strip() if execution_kind else None
        execution_status = execution_status.strip() if execution_status else None
        now = int(time.time())
        filename = os.path.join(self.path, "workspacesdata")
        if not os.path.exists(filename):
            return []
        try:
            with open(filename, "rb") as f:
                data = json.load(f)
                workspaces = [
                    winfo
                    for winfo in self._makeworkspacesinfo(
                        data["workspaces_data"], reponame
                    )
                    if winfo.name.startswith(prefix)
                ]
                if available_only:
                    workspaces = [
                        winfo
                        for winfo in workspaces
                        if not winfo.archived
                        and not (
                            winfo.lease_holder
                            and winfo.lease_expires_at
                            and int(winfo.lease_expires_at) > now
                        )
                    ]
                if agent_id:
                    workspaces = [
                        winfo for winfo in workspaces if winfo.agent_id == agent_id
                    ]
                if policy_labels:
                    requested = set(policy_labels)
                    workspaces = [
                        winfo
                        for winfo in workspaces
                        if requested.issubset(set(winfo.policy_labels or ()))
                    ]
                if shared_actor_ids:
                    requested = set(shared_actor_ids)
                    workspaces = [
                        winfo
                        for winfo in workspaces
                        if requested.issubset(set(winfo.shared_actor_ids or ()))
                    ]
                if snapshot_target is not None:
                    workspaces = [
                        winfo
                        for winfo in workspaces
                        if winfo.snapshot_target == snapshot_target
                    ]
                if materialized_snapshot is not None:
                    workspaces = [
                        winfo
                        for winfo in workspaces
                        if winfo.last_materialized_snapshot == materialized_snapshot
                    ]
                if checkout_hostname is not None or checkout_unixname is not None:
                    filtered = []
                    for winfo in workspaces:
                        locations = self.getcheckoutlocations(reponame, winfo.name)
                        if any(
                            (checkout_hostname is None or location.hostname == checkout_hostname)
                            and (
                                checkout_unixname is None
                                or location.unixname == checkout_unixname
                            )
                            for location in locations
                        ):
                            filtered.append(winfo)
                    workspaces = filtered
                if execution_snapshot is not None:
                    workspaces = [
                        winfo
                        for winfo in workspaces
                        if winfo.last_execution_snapshot == execution_snapshot
                    ]
                if execution_kind is not None:
                    workspaces = [
                        winfo
                        for winfo in workspaces
                        if winfo.last_execution_kind == execution_kind
                    ]
                if execution_status is not None:
                    workspaces = [
                        winfo
                        for winfo in workspaces
                        if winfo.last_execution_status == execution_status
                    ]
                return workspaces
        except Exception as e:
            raise ccerror.UnexpectedError(self._ui, e)

    def getworkspace(self, reponame, workspacename):
        winfos = self.getworkspaces(reponame, workspacename)
        match = [winfo for winfo in winfos if winfo.name == workspacename]
        if not match:
            return None
        return match[0]

    def createworkspace(self, reponame, workspace):
        existing = self.getworkspace(reponame, workspace)
        if existing:
            if existing.archived:
                self.updateworkspacearchive(reponame, workspace, False)
                return self.getworkspace(reponame, workspace)
            return existing

        allworkspaces = self.getworkspaces(reponame, None)
        created = _workspaceinfo(
            name=workspace,
            archived=False,
            version=1,
            reponame=reponame,
            owner=self._workspaceowner(workspace),
            created_at=int(time.time()),
        )
        allworkspaces.append(created)
        self._saveworkspaces(allworkspaces)
        return created

    def allocateworkspace(
        self,
        reponame,
        workspace,
        lease_holder=None,
        ttl_seconds=None,
        agent_id=None,
        policy_labels=None,
    ):
        allocated = self.createworkspace(reponame, workspace)
        policy_labels = tuple(policy_labels or [])
        if lease_holder is None and ttl_seconds is None:
            if agent_id or policy_labels:
                raise error.Abort(
                    _("allocation metadata requires holder and ttl")
                )
            return allocated
        if not lease_holder or ttl_seconds is None:
            raise error.Abort(_("allocation lease requires holder and ttl"))
        claimed = self.claimworkspace(reponame, workspace, lease_holder, ttl_seconds)
        if not agent_id and not policy_labels:
            return claimed
        allworkspaces = [
            winfo
            for winfo in self.getworkspaces(reponame, None)
            if winfo.name != workspace
        ]
        updated = _workspaceinfo(
            claimed,
            reponame=reponame,
            agent_id=agent_id,
            policy_labels=policy_labels or claimed.policy_labels,
        )
        allworkspaces.append(updated)
        self._saveworkspaces(allworkspaces)
        return updated

    def claimworkspace(self, reponame, workspace, lease_holder, ttl_seconds):
        if not lease_holder:
            raise error.Abort(_("lease holder cannot be empty"))
        try:
            ttl_seconds = int(ttl_seconds)
        except ValueError:
            raise error.Abort(_("lease ttl must be an integer"))
        if ttl_seconds <= 0:
            raise error.Abort(_("lease ttl must be greater than 0"))
        now = int(time.time())
        found = self.getworkspace(reponame, workspace)
        if not found:
            raise error.Abort(_("unknown workspace: %s") % workspace)
        if found.archived:
            raise error.Abort(_("workspace is archived: %s") % workspace)
        if (
            found.lease_holder
            and found.lease_expires_at
            and int(found.lease_expires_at) > now
            and found.lease_holder != lease_holder
        ):
            raise error.Abort(
                _("workspace %s is leased by %s") % (workspace, found.lease_holder)
            )

        allworkspaces = [
            winfo
            for winfo in self.getworkspaces(reponame, None)
            if winfo.name != workspace
        ]
        updated = _workspaceinfo(
            found,
            reponame=reponame,
            lease_holder=lease_holder,
            lease_expires_at=now + ttl_seconds,
        )
        allworkspaces.append(updated)
        self._saveworkspaces(allworkspaces)
        return updated

    def releaseworkspace(self, reponame, workspace, lease_holder):
        if not lease_holder:
            raise error.Abort(_("lease holder cannot be empty"))
        now = int(time.time())
        found = self.getworkspace(reponame, workspace)
        if not found:
            raise error.Abort(_("unknown workspace: %s") % workspace)
        if (
            found.lease_holder
            and found.lease_expires_at
            and int(found.lease_expires_at) > now
            and found.lease_holder != lease_holder
        ):
            raise error.Abort(
                _("workspace %s is leased by %s") % (workspace, found.lease_holder)
            )

        allworkspaces = [
            winfo
            for winfo in self.getworkspaces(reponame, None)
            if winfo.name != workspace
        ]
        updated = _workspaceinfo(
            found,
            reponame=reponame,
            lease_holder=None,
            lease_expires_at=None,
        )
        allworkspaces.append(updated)
        self._saveworkspaces(allworkspaces)
        return updated

    def updateworkspacepolicy(self, reponame, workspace, policy_labels):
        normalized_labels = tuple(
            dict.fromkeys(
                label.strip() for label in (policy_labels or []) if label.strip()
            )
        )
        now = int(time.time())
        found = self.getworkspace(reponame, workspace)
        if not found:
            raise error.Abort(_("unknown workspace: %s") % workspace)
        if (
            found.lease_holder
            and found.lease_expires_at
            and int(found.lease_expires_at) > now
        ):
            raise error.Abort(
                _("workspace %s is leased by %s") % (workspace, found.lease_holder)
            )
        if normalized_labels == tuple(found.policy_labels or ()):
            return found

        allworkspaces = [
            winfo for winfo in self.getworkspaces(reponame, None) if winfo.name != workspace
        ]
        updated = _workspaceinfo(
            found,
            reponame=reponame,
            version=found.version + 1,
            policy_labels=normalized_labels,
        )
        allworkspaces.append(updated)
        self._saveworkspaces(allworkspaces)
        return updated

    def updateworkspacesnapshot(self, reponame, workspace, snapshot_target):
        now = int(time.time())
        found = self.getworkspace(reponame, workspace)
        if not found:
            raise error.Abort(_("unknown workspace: %s") % workspace)
        if (
            found.lease_holder
            and found.lease_expires_at
            and int(found.lease_expires_at) > now
        ):
            raise error.Abort(
                _("workspace %s is leased by %s") % (workspace, found.lease_holder)
            )

        normalized_target = snapshot_target.hex() if hasattr(snapshot_target, "hex") else snapshot_target
        if normalized_target is not None:
            refs = self.getreferences(reponame, workspace, 0)
            snapshots = [baseservice.snapshotcommit(snapshot) for snapshot in refs.snapshots or []]
            if normalized_target not in snapshots:
                raise error.Abort(
                    _("snapshot %s is not tracked in workspace %s")
                    % (normalized_target, workspace)
                )
        if normalized_target == found.snapshot_target:
            return found

        allworkspaces = [
            winfo for winfo in self.getworkspaces(reponame, None) if winfo.name != workspace
        ]
        updated = _workspaceinfo(
            found,
            reponame=reponame,
            version=found.version + 1,
            snapshot_target=normalized_target,
        )
        allworkspaces.append(updated)
        self._saveworkspaces(allworkspaces)
        return updated

    def updateworkspacematerialization(
        self,
        reponame,
        workspace,
        materialized_snapshot,
        checkout_hostname=None,
        checkout_unixname=None,
    ):
        found = self.getworkspace(reponame, workspace)
        if not found:
            raise error.Abort(_("unknown workspace: %s") % workspace)

        normalized_target = (
            materialized_snapshot.hex()
            if hasattr(materialized_snapshot, "hex")
            else materialized_snapshot
        )
        if normalized_target is not None:
            refs = self.getreferences(reponame, workspace, 0)
            snapshots = [
                baseservice.snapshotcommit(snapshot) for snapshot in refs.snapshots or []
            ]
            if normalized_target not in snapshots:
                raise error.Abort(
                    _("snapshot %s is not tracked in workspace %s")
                    % (normalized_target, workspace)
                )

        normalized_checkout_hostname = (
            checkout_hostname.strip() if checkout_hostname else None
        )
        normalized_checkout_unixname = (
            checkout_unixname.strip() if checkout_unixname else None
        )
        if (
            normalized_target == found.last_materialized_snapshot
            and found.last_materialized_checkout_hostname
            == (normalized_checkout_hostname if normalized_target is not None else None)
            and found.last_materialized_checkout_unixname
            == (normalized_checkout_unixname if normalized_target is not None else None)
            and found.materialization_checkout_hostname == normalized_checkout_hostname
            and found.materialization_checkout_unixname == normalized_checkout_unixname
            and (
                normalized_target is None
                or found.last_materialized_by == found.lease_holder
            )
        ):
            return found

        allworkspaces = [
            winfo for winfo in self.getworkspaces(reponame, None) if winfo.name != workspace
        ]
        updated = _workspaceinfo(
            found,
            reponame=reponame,
            last_materialized_snapshot=normalized_target,
            last_materialized_at=(int(time.time()) if normalized_target is not None else None),
            last_materialized_by=(
                found.lease_holder if normalized_target is not None else None
            ),
            last_materialized_checkout_hostname=(
                normalized_checkout_hostname if normalized_target is not None else None
            ),
            last_materialized_checkout_unixname=(
                normalized_checkout_unixname if normalized_target is not None else None
            ),
            materialization_checkout_hostname=normalized_checkout_hostname,
            materialization_checkout_unixname=normalized_checkout_unixname,
        )
        allworkspaces.append(updated)
        self._saveworkspaces(allworkspaces)
        return updated

    def updateworkspaceexecution(
        self,
        reponame,
        workspace,
        execution_snapshot,
        execution_kind,
        execution_status,
    ):
        found = self.getworkspace(reponame, workspace)
        if not found:
            raise error.Abort(_("unknown workspace: %s") % workspace)
        if found.archived:
            raise error.Abort(_("workspace is archived: %s") % workspace)

        normalized_snapshot = (
            execution_snapshot.hex()
            if hasattr(execution_snapshot, "hex")
            else execution_snapshot
        )
        normalized_kind = execution_kind.strip() if execution_kind else None
        normalized_status = execution_status.strip() if execution_status else None
        clear_requested = (
            normalized_snapshot is None
            and normalized_kind is None
            and normalized_status is None
        )
        if not clear_requested and (
            normalized_snapshot is None
            or not normalized_kind
            or not normalized_status
        ):
            raise error.Abort(
                _(
                    "execution snapshot, kind, and status must be provided together"
                )
            )
        if normalized_snapshot is not None:
            refs = self.getreferences(reponame, workspace, 0)
            snapshots = [
                baseservice.snapshotcommit(snapshot) for snapshot in refs.snapshots or []
            ]
            if normalized_snapshot not in snapshots:
                raise error.Abort(
                    _("snapshot %s is not tracked in workspace %s")
                    % (normalized_snapshot, workspace)
                )

        if (
            clear_requested
            and found.last_execution_snapshot is None
            and found.last_execution_kind is None
            and found.last_execution_status is None
            and found.last_execution_at is None
            and found.last_execution_by is None
        ):
            return found

        allworkspaces = [
            winfo for winfo in self.getworkspaces(reponame, None) if winfo.name != workspace
        ]
        updated = _workspaceinfo(
            found,
            reponame=reponame,
            last_execution_snapshot=normalized_snapshot,
            last_execution_kind=normalized_kind,
            last_execution_status=normalized_status,
            last_execution_at=(int(time.time()) if not clear_requested else None),
            last_execution_by=(found.lease_holder if not clear_requested else None),
        )
        allworkspaces.append(updated)
        self._saveworkspaces(allworkspaces)
        return updated

    def _saveworkspaces(self, data):
        filename = os.path.join(self.path, "workspacesdata")
        with open(filename, "wb") as f:
            f.write(
                json.dumps(
                    {
                        "workspaces_data": {
                            "workspaces": [
                                {
                                    "name": item.name,
                                    "archived": item.archived,
                                    "version": item.version,
                                    "owner": item.owner,
                                    "created_at": item.created_at,
                                    "lease_holder": item.lease_holder,
                                    "lease_expires_at": item.lease_expires_at,
                                    "agent_id": item.agent_id,
                                    "policy_labels": list(item.policy_labels or []),
                                    "snapshot_target": item.snapshot_target,
                                    "last_materialized_snapshot": item.last_materialized_snapshot,
                                    "last_materialized_at": item.last_materialized_at,
                                    "last_materialized_by": item.last_materialized_by,
                                    "last_materialized_checkout_hostname": item.last_materialized_checkout_hostname,
                                    "last_materialized_checkout_unixname": item.last_materialized_checkout_unixname,
                                    "materialization_checkout_hostname": item.materialization_checkout_hostname,
                                    "materialization_checkout_unixname": item.materialization_checkout_unixname,
                                    "last_execution_snapshot": item.last_execution_snapshot,
                                    "last_execution_kind": item.last_execution_kind,
                                    "last_execution_status": item.last_execution_status,
                                    "last_execution_at": item.last_execution_at,
                                    "last_execution_by": item.last_execution_by,
                                }
                                for item in data
                            ]
                        }
                    }
                ).encode()
            )

    def updateworkspacearchive(self, reponame, workspace, archived):
        """Archive or Restore the given workspace"""
        allworkspaces = self.getworkspaces(reponame, None)
        found = next(
            (winfo for winfo in allworkspaces if winfo.name == workspace), None
        )
        if found:
            if found.archived == archived:
                return
            allworkspaces = [
                winfo for winfo in allworkspaces if winfo.name != workspace
            ]
            allworkspaces.append(
                _workspaceinfo(
                    found,
                    name=found.name,
                    archived=archived,
                    version=found.version + 1,
                    reponame=reponame,
                )
            )
            self._saveworkspaces(allworkspaces)
        else:
            raise error.Abort(_("unknown workspace: %s") % workspace)

    def renameworkspace(self, reponame, workspace, new_workspace):
        """Rename the given workspace"""
        allworkspaces = self.getworkspaces(reponame, None)
        if next(
            (winfo for winfo in allworkspaces if winfo.name == new_workspace), None
        ):
            raise error.Abort(_("workspace: '%s' already exists") % new_workspace)

        found = next(
            (winfo for winfo in allworkspaces if winfo.name == workspace), None
        )
        if found:
            # update the list of workspaces
            allworkspaces = [
                winfo for winfo in allworkspaces if winfo.name != workspace
            ]
            allworkspaces.append(
                _workspaceinfo(
                    found,
                    name=new_workspace,
                    reponame=reponame,
                )
            )
            # rename bunch of files:
            for name in [
                "usersmartlogdata",
                "checkoutlocations",
                "usersmartlogbyversiondata",
                "nodedata",
                "commitcloudservicedb",
            ]:
                src = os.path.join(self.path, self._workspacefilename(name, workspace))
                dst = os.path.join(
                    self.path, self._workspacefilename(name, new_workspace)
                )
                if os.path.exists(src):
                    os.rename(src, dst)
            self._saveworkspaces(allworkspaces)
        else:
            raise error.Abort(_("unknown workspace: %s") % workspace)

    def shareworkspace(self, reponame, workspace):
        """Enable sharing for the given workspace"""
        raise NotImplementedError  # Since auth is disabled in tests

    def rollbackworkspace(self, reponame, workspace, version):
        """Rollback the given workspace to a specific version"""
        raise NotImplementedError  # Since commit cloud history is not supported in the tests yet

    def cleanupworkspace(self, reponame, workspace):
        """Cleanup unnecessary remote bookmarks from the given workspace"""
        raise NotImplementedError  # Not supported in the tests yet
