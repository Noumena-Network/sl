# Copyright (c) Meta Platforms, Inc. and affiliates.
#
# This software may be used and distributed according to the terms of the
# GNU General Public License version 2.


# Standard Library
import abc
import collections

import bindings
from sapling import node as nodemod
from sapling.graphmod import CHANGESET, GRANDPARENT, PARENT


def _joinremotename(remote, name):
    return "/".join([remote, name])


def _splitremotename(remotename):
    name = ""
    if "/" in remotename:
        remote, name = remotename.split("/", 1)
    return remote, name


abstractmethod = abc.abstractmethod
References = collections.namedtuple(
    "References",
    "version heads bookmarks headdates remotebookmarks snapshots",
)
NodeInfo = collections.namedtuple(
    "NodeInfo", "node bookmarks parents author date message phase"
)
SmartlogInfo = collections.namedtuple(
    "SmartlogInfo", "dag public draft version timestamp nodeinfos"
)
WorkspaceInfo = collections.namedtuple(
    "WorkspaceInfo",
    "name reponame archived version owner created_at lease_holder lease_expires_at agent_id policy_labels shared_actor_ids snapshot_target last_materialized_snapshot last_materialized_at last_materialized_by last_materialized_checkout_hostname last_materialized_checkout_unixname materialization_checkout_hostname materialization_checkout_unixname last_execution_snapshot last_execution_kind last_execution_status last_execution_at last_execution_by draft_lease_epoch draft_current_view_id draft_current_operation_id draft_state_root draft_state_bundle",
    defaults=(
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        (),
        (),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    ),
)
CheckoutLocationInfo = collections.namedtuple(
    "CheckoutLocationInfo",
    "hostname commit checkout_path shared_path timestamp unixname",
)

PUBLICPHASE = "public"


def makesnapshot(
    commit,
    bubble_id=None,
    created_at=None,
    bubble_expiration_timestamp=None,
    author=None,
    labels=None,
    agent_id=None,
    reason=None,
):
    if hasattr(commit, "hex"):
        commit = commit.hex()

    snapshot = {"commit": commit}
    if bubble_id is not None:
        snapshot["bubble_id"] = int(bubble_id)
    if created_at is not None:
        snapshot["created_at"] = int(created_at)
    if bubble_expiration_timestamp is not None:
        snapshot["bubble_expiration_timestamp"] = int(bubble_expiration_timestamp)
    if author is not None:
        snapshot["author"] = str(author)
    snapshot["labels"] = list(collections.OrderedDict.fromkeys(labels or ()))
    if agent_id is not None:
        snapshot["agent_id"] = str(agent_id)
    if reason is not None:
        snapshot["reason"] = str(reason)
    return snapshot


def normalizesnapshot(snapshot):
    if isinstance(snapshot, dict):
        return makesnapshot(
            snapshot.get("commit"),
            bubble_id=snapshot.get("bubble_id", snapshot.get("bubble")),
            created_at=snapshot.get("created_at"),
            bubble_expiration_timestamp=snapshot.get("bubble_expiration_timestamp"),
            author=snapshot.get("author"),
            labels=snapshot.get("labels"),
            agent_id=snapshot.get("agent_id"),
            reason=snapshot.get("reason"),
        )
    if hasattr(snapshot, "commit"):
        return makesnapshot(
            getattr(snapshot, "commit"),
            bubble_id=getattr(snapshot, "bubble_id", getattr(snapshot, "bubble", None)),
            created_at=getattr(snapshot, "created_at", None),
            bubble_expiration_timestamp=getattr(
                snapshot, "bubble_expiration_timestamp", None
            ),
            author=getattr(snapshot, "author", None),
            labels=getattr(snapshot, "labels", None),
            agent_id=getattr(snapshot, "agent_id", None),
            reason=getattr(snapshot, "reason", None),
        )

    return makesnapshot(snapshot)


def makecheckoutlocation(
    hostname,
    commit,
    checkout_path,
    shared_path,
    timestamp,
    unixname,
):
    if hasattr(commit, "hex"):
        commit = commit.hex()

    return CheckoutLocationInfo(
        hostname=str(hostname),
        commit=str(commit),
        checkout_path=str(checkout_path),
        shared_path=str(shared_path),
        timestamp=int(timestamp) if timestamp is not None else None,
        unixname=str(unixname),
    )


def normalizecheckoutlocation(location):
    if isinstance(location, dict):
        return makecheckoutlocation(
            location.get("hostname", ""),
            location.get("commit", ""),
            location.get("checkout_path", ""),
            location.get("shared_path", ""),
            location.get("timestamp"),
            location.get("unixname", ""),
        )
    if hasattr(location, "commit"):
        return makecheckoutlocation(
            getattr(location, "hostname", ""),
            getattr(location, "commit", ""),
            getattr(location, "checkout_path", ""),
            getattr(location, "shared_path", ""),
            getattr(location, "timestamp", None),
            getattr(location, "unixname", ""),
        )

    raise TypeError("unsupported checkout location %r" % (location,))


def normalizecheckoutlocations(locations):
    return [normalizecheckoutlocation(location) for location in locations]


def normalizesnapshots(snapshots):
    merged = collections.OrderedDict()
    for snapshot in snapshots or []:
        normalized = normalizesnapshot(snapshot)
        commit = normalized["commit"]
        merged.setdefault(commit, {"commit": commit})
        merged[commit].update(normalized)
    return list(merged.values())


def snapshotcommit(snapshot):
    return normalizesnapshot(snapshot)["commit"]


def snapshotcommits(snapshots):
    return [snapshot["commit"] for snapshot in normalizesnapshots(snapshots)]


def mergesnapshots(*snapshot_lists):
    snapshots = []
    for snapshot_list in snapshot_lists:
        snapshots.extend(snapshot_list or [])
    return normalizesnapshots(snapshots)


class FakeCtx:
    """fake ctx for fake smartlog from fake nodes"""

    def __init__(self, repo, nodeinfo, rev):
        self._nodeinfo = nodeinfo
        self._repo = repo
        self._rev = rev

    def node(self):
        return self._nodeinfo.node

    def parents(self):
        return self._nodeinfo.parents

    def obsolete(self):
        return False

    def hex(self):
        return nodemod.hex(self._nodeinfo.node)

    def phasestr(self):
        return self._nodeinfo.phase

    def mutable(self):
        return self.phasestr() != PUBLICPHASE

    def description(self):
        return self._nodeinfo.message

    def repo(self):
        return self._repo

    def rev(self):
        return self._rev

    def bookmarks(self):
        return self._nodeinfo.bookmarks

    def user(self):
        return self._nodeinfo.author

    def date(self):
        return (self._nodeinfo.date, 0)

    def files(self):
        return []

    def extra(self):
        return {}


def topological(graph):
    tovisit = sorted(graph.keys())
    order, state = collections.deque(), {}

    def dfs(node):
        GRAY, BLACK = 0, 1
        state[node] = GRAY
        for k in graph.get(node, ()):
            sk = state.get(k, None)
            if sk == GRAY:
                raise ValueError("cycle detected")
            if sk == BLACK:
                continue
            dfs(k)
        order.appendleft(node)
        state[node] = BLACK

    while tovisit:
        node = tovisit.pop()
        if node not in state:
            dfs(node)
    return order


class SingletonDecorator:
    def __init__(self, klass):
        self.klass = klass
        self.instance = None

    def __call__(self, *args, **kwds):
        if not self.instance:
            self.instance = self.klass(*args, **kwds)
        return self.instance


class BaseService(abc.ABC):
    @staticmethod
    def _makeemptyreferences(version):
        return References(version, None, None, None, None, None)

    @classmethod
    def _makereferences(cls, data):
        """Makes a References object from JSON data

        JSON data must represent json serialization of
        //scm/commitcloud/if/CommitCloudService.thrift
        struct ReferencesData

        Result represents struct References from this module
        """
        version = data["version"]
        newheads = [h for h in data.get("heads", [])]
        newbookmarks = {n: v for n, v in data.get("bookmarks", {}).items()}
        headdates = {h: d for h, d in data.get("head_dates", {}).items()}
        newremotebookmarks = cls._decoderemotebookmarks(
            data.get("remote_bookmarks", [])
        )
        snapshots = normalizesnapshots(data.get("snapshots", []))

        return References(
            version,
            newheads,
            newbookmarks,
            headdates,
            newremotebookmarks,
            snapshots,
        )

    @staticmethod
    def _makeremotebookmarks(remotebookmarks):
        """Makes a RemoteBookmark object from dictionary '{remotename: node}'
        or list '[remotename, ...]'.

            Result represents struct RemoteBookmark from
            //scm/commitcloud/if/CommitCloudService.thrift module.
        """
        remotebookslist = []

        def appendremotebook(remotename, node=None):
            remote, name = _splitremotename(remotename)
            remotebook = {"remote": remote, "name": name}
            if node:
                remotebook["node"] = node
            remotebookslist.append(remotebook)

        if type(remotebookmarks) is dict:
            for remotename, node in remotebookmarks.items():
                appendremotebook(remotename, node)
        else:
            for remotename in remotebookmarks:
                appendremotebook(remotename)
        return remotebookslist

    @staticmethod
    def _decoderemotebookmarks(remotebookmarks):
        """Turns a list of thrift remotebookmarks into a dictionary of remote bookmarks"""
        return {
            _joinremotename(book["remote"], book["name"]): book["node"]
            for book in remotebookmarks
        }

    @abstractmethod
    def check(self):
        """Returns True if the connection to the service is ok"""

    @abstractmethod
    def updatereferences(
        self,
        reponame,
        workspace,
        version,
        oldheads,
        newheads,
        oldbookmarks,
        newbookmarks,
        oldremotebookmarks,
        newremotebookmarks,
        oldsnapshots,
        newsnapshots,
        clientinfo,
        leaseholder=None,
    ):
        """Updates the references to a new version.

        If the update was successful, returns `(True, references)`, where
        `references` is a References object containing the new version.

        If the update was not successful, returns `(False, references)`,
        where `references` is a References object containing the current
        version, including its heads and bookmarks.
        """

    @abstractmethod
    def getreferences(self, reponame, workspace, baseversion, clientinfo):
        """Gets the current references if they differ from the base version"""

    @abstractmethod
    def getsmartlog(self, reponame, workspace, repo, flags=[]):
        """Gets the workspace smartlog"""

    @abstractmethod
    def getsmartlogbyversion(
        self, reponame, workspace, repo, date, version, limit, flags=[]
    ):
        """Gets the workspace smartlog by version"""

    @abstractmethod
    def getworkspaces(
        self,
        reponame,
        prefix,
        available_only=False,
        agent_id=None,
        policy_labels=None,
        snapshot_target=None,
        materialized_snapshot=None,
        checkout_hostname=None,
        checkout_unixname=None,
        execution_snapshot=None,
        execution_kind=None,
        execution_status=None,
    ):
        """Gets the list of workspaces for the given prefix"""

    @abstractmethod
    def getworkspace(self, reponame, workspacename):
        """Gets the workspace information if it exists for the given full workspace name.

        Return type is Optional[WorkspaceInfo]
        """

    @abstractmethod
    def getcheckoutlocations(self, reponame, workspace):
        """Get the known checkout locations for the given workspace"""

    @abstractmethod
    def createworkspace(self, reponame, workspace):
        """Ensure the workspace exists and return its workspace info"""

    @abstractmethod
    def allocateworkspace(
        self,
        reponame,
        workspace,
        lease_holder=None,
        ttl_seconds=None,
        agent_id=None,
        policy_labels=None,
    ):
        """Allocate the workspace and return its workspace info"""

    @abstractmethod
    def claimworkspace(self, reponame, workspace, lease_holder, ttl_seconds):
        """Claim or renew a workspace lease and return its workspace info"""

    @abstractmethod
    def releaseworkspace(self, reponame, workspace, lease_holder):
        """Release a workspace lease and return its workspace info"""

    @abstractmethod
    def updateworkspacepolicy(self, reponame, workspace, policy_labels):
        """Update allocator policy labels for the given workspace"""

    @abstractmethod
    def updateworkspacesnapshot(self, reponame, workspace, snapshot_target):
        """Update the default snapshot target for the given workspace"""

    @abstractmethod
    def updateworkspacematerialization(
        self,
        reponame,
        workspace,
        materialized_snapshot,
        checkout_hostname=None,
        checkout_unixname=None,
    ):
        """Record the last materialized snapshot for the given workspace"""

    @abstractmethod
    def updateworkspaceexecution(
        self, reponame, workspace, execution_snapshot, execution_kind, execution_status
    ):
        """Record the last execution result for the given workspace"""

    @abstractmethod
    def updateworkspacearchive(self, reponame, workspace, archive):
        """Archive or Restore the given workspace"""

    @abstractmethod
    def renameworkspace(self, reponame, workspace, new_workspace):
        """Rename the given workspace"""

    @abstractmethod
    def shareworkspace(self, reponame, workspace):
        """Enable sharing for the given workspace"""

    @abstractmethod
    def rollbackworkspace(self, reponame, workspace, version):
        """Rollback the given workspace to a specific version"""

    @abstractmethod
    def cleanupworkspace(self, reponame, workspace):
        """Cleanup unnecessary remote bookmarks from the given workspace"""

    @staticmethod
    def _makesmartloginfo(data):
        """Returns a SmartlogInfo that supports DAG operations like heads, parents,
        roots, ancestors, descendants, etc.
        """
        nodeinfos = _makenodes(data)
        version = data.get("version")
        timestamp = data.get("timestamp")

        public = _getpublic(nodeinfos)

        # Sort public by date. Connect them. Assume they form a linear history.
        # XXX: This can be incorrect if public history is not linear or not
        # sorted by date. However, nodeinfos only have limited information and
        # sort by date is the best effort we can do here.
        public.sort(key=lambda node: (nodeinfos[node].date, node), reverse=True)

        # {node: [parentnode]}
        publicparents = {node: public[i + 1 : i + 2] for i, node in enumerate(public)}

        def getparents(node):
            parents = publicparents.get(node)
            if parents is None:
                parents = [p for p in nodeinfos[node].parents if p in nodeinfos]
            return parents

        commits = bindings.dag.commits.openmemory()
        commit_list = [
            (node, getparents(node), b"") for node in sorted(nodeinfos.keys())
        ]
        commits.addcommits(commit_list)
        dag = commits.dag()
        return SmartlogInfo(
            dag=dag,
            public=public,
            draft=list(dag.all() - public),
            nodeinfos=nodeinfos,
            version=version,
            timestamp=timestamp,
        )

    @staticmethod
    def _makeworkspacesinfo(workspacesinfos, reponame=None):
        result = []
        for workspacesinfo in workspacesinfos["workspaces"]:
            snapshot_target = workspacesinfo.get("snapshot_target")
            if hasattr(snapshot_target, "hex"):
                snapshot_target = snapshot_target.hex()
            last_materialized_snapshot = workspacesinfo.get("last_materialized_snapshot")
            if hasattr(last_materialized_snapshot, "hex"):
                last_materialized_snapshot = last_materialized_snapshot.hex()
            last_execution_snapshot = workspacesinfo.get("last_execution_snapshot")
            if hasattr(last_execution_snapshot, "hex"):
                last_execution_snapshot = last_execution_snapshot.hex()
            result.append(
                WorkspaceInfo(
                    name=workspacesinfo["name"],
                    reponame=reponame if reponame else workspacesinfo["reponame"],
                    archived=bool(workspacesinfo["archived"]),
                    version=int(workspacesinfo["version"]),
                    owner=workspacesinfo.get("owner"),
                    created_at=workspacesinfo.get("created_at"),
                    lease_holder=workspacesinfo.get("lease_holder"),
                    lease_expires_at=workspacesinfo.get("lease_expires_at"),
                    agent_id=workspacesinfo.get("agent_id"),
                    policy_labels=tuple(workspacesinfo.get("policy_labels") or ()),
                    draft_lease_epoch=workspacesinfo.get("draft_lease_epoch"),
                    draft_current_view_id=(
                        workspacesinfo.get("draft_current_view_id").hex()
                        if hasattr(workspacesinfo.get("draft_current_view_id"), "hex")
                        else workspacesinfo.get("draft_current_view_id")
                    ),
                    draft_current_operation_id=(
                        workspacesinfo.get("draft_current_operation_id").hex()
                        if hasattr(workspacesinfo.get("draft_current_operation_id"), "hex")
                        else workspacesinfo.get("draft_current_operation_id")
                    ),
                    draft_state_root=workspacesinfo.get("draft_state_root"),
                    snapshot_target=snapshot_target,
                    last_materialized_snapshot=last_materialized_snapshot,
                    last_materialized_at=workspacesinfo.get("last_materialized_at"),
                    last_materialized_by=workspacesinfo.get("last_materialized_by"),
                    last_materialized_checkout_hostname=workspacesinfo.get(
                        "last_materialized_checkout_hostname"
                    ),
                    last_materialized_checkout_unixname=workspacesinfo.get(
                        "last_materialized_checkout_unixname"
                    ),
                    materialization_checkout_hostname=workspacesinfo.get(
                        "materialization_checkout_hostname"
                    ),
                    materialization_checkout_unixname=workspacesinfo.get(
                        "materialization_checkout_unixname"
                    ),
                    last_execution_snapshot=last_execution_snapshot,
                    last_execution_kind=workspacesinfo.get("last_execution_kind"),
                    last_execution_status=workspacesinfo.get("last_execution_status"),
                    last_execution_at=workspacesinfo.get("last_execution_at"),
                    last_execution_by=workspacesinfo.get("last_execution_by"),
                )
            )
        return result

    @staticmethod
    def makedagwalker(smartloginfo, repo):
        """cset DAG generator yielding (id, CHANGESET, ctx, [parentids]) tuples

        This generator function walks the given fake nodes.

        Return firstbranch, dagwalker tuple.
        """

        public = smartloginfo.public
        publicset = set(public)
        dag = smartloginfo.dag.beautify(public)

        def createctx(repo, node):
            return FakeCtx(repo, smartloginfo.nodeinfos[node], node)

        def parentwithstyle(node, p):
            if node not in publicset:
                return (PARENT, p)
            if p in smartloginfo.nodeinfos[node].parents:
                return (PARENT, p)
            return (GRANDPARENT, p)

        def dagwalker():
            for node in dag.all():
                ctx = createctx(repo, node)
                parents = [parentwithstyle(node, p) for p in dag.parentnames(node)]
                yield (node, CHANGESET, ctx, parents)

        firstbranch = public[0:1]
        return firstbranch, dagwalker()

    @staticmethod
    def makedagwalkerwithparents(smartloginfo, repo):
        """cset DAG generator yielding (id, CHANGESET, ctx, [parent ctxs]) tuples

        This generator function walks the given fake nodes.

        Return firstbranch, dagwalker tuple.
        """

        public = smartloginfo.public
        dag = smartloginfo.dag.beautify(public)

        def createctx(repo, node, rev=None):
            return FakeCtx(repo, smartloginfo.nodeinfos[node], rev)

        def dagwalker():
            for node in dag.all():
                ctx = createctx(repo, node, node)
                parents = [createctx(repo, p) for p in dag.parentnames(node)]

                def gen_parents():
                    return parents

                ctx.parents = gen_parents
                yield (node, CHANGESET, ctx, parents)

        firstbranch = public[0:1]
        return firstbranch, dagwalker()


def _makenodes(data):
    nodes = {}
    for nodeinfo in data["nodes"]:
        node = nodemod.bin(nodeinfo["node"])
        parents = [nodemod.bin(p) for p in nodeinfo["parents"]]
        bookmarks = nodeinfo["bookmarks"]
        author = nodeinfo["author"]
        date = int(nodeinfo["date"])
        message = nodeinfo["message"]
        phase = nodeinfo["phase"]
        if "remote_bookmarks" in nodeinfo:
            bookmarks.extend(
                "%s/%s" % (bm["remote"], bm["name"])
                for bm in nodeinfo["remote_bookmarks"] or []
            )
        nodes[node] = NodeInfo(node, bookmarks, parents, author, date, message, phase)
    return nodes


def _getpublic(nodeinfos):
    """Get binary public nodes"""
    return [node for node, info in nodeinfos.items() if info.phase == PUBLICPHASE]
