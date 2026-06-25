# Copyright (c) Meta Platforms, Inc. and affiliates.
#
# This software may be used and distributed according to the terms of the
# GNU General Public License version 2.

import time
from typing import Dict, List, Optional, TypedDict

from bindings import serde
from sapling import perftrace


class SnapshotMetadata(TypedDict, total=False):
    """
    Metadata for a single snapshot/changeset.
    Metadata is cached on snapshot creation.

    Fields:
        bubble: Bubble number for this changeset
        created_at: Unix timestamp when this metadata was created
        bubble_expiration_timestamp: Unix timestamp when the bubble expires (optional)
        author: Snapshot author captured at creation time
        labels: Snapshot labels captured from the remote service
        agent_id: Agent identifier captured at snapshot creation time
        reason: Snapshot creation reason captured at snapshot creation time
    """

    bubble: int
    created_at: float
    bubble_expiration_timestamp: float
    author: str
    labels: List[str]
    agent_id: str
    reason: str


class SnapshotMetadatas(TypedDict, total=False):
    """
    Container for all snapshot metadata.
    This is stored in the metalog as a JSON document and suits as a local cache.
    If metadata is missing or corrupted, we fall back to the remote source of truth.

    This uses a bounded storage approach suitable for metalog:
    - Uses a single static key "snapshot_metadata"
    - Implements LRU eviction to prevent unbounded growth
    - Stores most recent N snapshots (configurable)

    Fields:
        snapshots: Legacy unscoped mapping from changeset ID to metadata
        workspace_snapshots: Workspace-scoped snapshot metadata buckets
        latest_snapshots: Workspace-scoped latest snapshot pointers
    """

    snapshots: Dict[bytes, SnapshotMetadata]
    workspace_snapshots: Dict[str, Dict[bytes, SnapshotMetadata]]
    latest_snapshots: Dict[str, bytes]


LATESTSNAPSHOT = "latestsnapshot"
SNAPSHOT_METADATA = "snapshot_metadata"

# Eviction thresholds for snapshot metadata to prevent unbounded growth
# When we reach EVICTION_THRESHOLD, we evict down to EVICTION_TARGET
# This provides hysteresis to avoid frequent evictions
EVICTION_THRESHOLD = 1000  # Start eviction when we have this many entries
EVICTION_TARGET = 100  # Keep this many entries after eviction


def _currentworkspace(repo) -> Optional[str]:
    try:
        from sapling.ext.commitcloud import workspace as ccworkspace

        return ccworkspace.currentworkspace(repo)
    except Exception:
        return None


def _getsnapshotbucket(
    metadatas: SnapshotMetadatas, workspace: Optional[str]
) -> Dict[bytes, SnapshotMetadata]:
    workspace_snapshots = metadatas.get("workspace_snapshots")
    if workspace is not None and workspace_snapshots is not None:
        return dict(workspace_snapshots.get(workspace, {}))
    return dict(metadatas.get("snapshots", {}))


def _setsnapshotbucket(
    metadatas: SnapshotMetadatas,
    workspace: Optional[str],
    snapshots: Dict[bytes, SnapshotMetadata],
) -> None:
    if workspace is None:
        if snapshots:
            metadatas["snapshots"] = snapshots
        else:
            metadatas.pop("snapshots", None)
        return

    workspace_snapshots = dict(metadatas.get("workspace_snapshots", {}))
    if snapshots:
        workspace_snapshots[workspace] = snapshots
    else:
        workspace_snapshots.pop(workspace, None)

    if workspace_snapshots:
        metadatas["workspace_snapshots"] = workspace_snapshots
    else:
        metadatas.pop("workspace_snapshots", None)


def _getlatestsnapshot(
    metadatas: SnapshotMetadatas, workspace: Optional[str]
) -> Optional[bytes]:
    if workspace is None:
        return None
    return metadatas.get("latest_snapshots", {}).get(workspace)


def _setlatestsnapshot(
    ml, metadatas: SnapshotMetadatas, workspace: Optional[str], snapshot: Optional[bytes]
) -> None:
    if workspace is None:
        if snapshot is None:
            ml.remove(LATESTSNAPSHOT)
        else:
            ml.set(LATESTSNAPSHOT, snapshot)
        return

    latest_snapshots = dict(metadatas.get("latest_snapshots", {}))
    if snapshot is None:
        latest_snapshots.pop(workspace, None)
    else:
        latest_snapshots[workspace] = snapshot

    if latest_snapshots:
        metadatas["latest_snapshots"] = latest_snapshots
    else:
        metadatas.pop("latest_snapshots", None)


def _computelatestsnapshot(
    snapshots: Dict[bytes, SnapshotMetadata],
) -> Optional[bytes]:
    latest_snapshot = None
    latest_created_at = None
    for snapshot, metadata in snapshots.items():
        created_at = metadata.get("created_at")
        if latest_snapshot is None or (
            created_at is not None
            and (latest_created_at is None or created_at >= latest_created_at)
        ):
            latest_snapshot = snapshot
            latest_created_at = created_at
    return latest_snapshot


@perftrace.tracefunc("Fetch latest snapshot")
def fetchlatestsnapshot(repoorml):
    if hasattr(repoorml, "metalog"):
        repo = repoorml
        ml = repo.metalog()
        workspace = _currentworkspace(repo)
        metadatas = readmetadatas(ml)
        if workspace is not None and (
            "workspace_snapshots" in metadatas or "latest_snapshots" in metadatas
        ):
            latest_snapshot = _getlatestsnapshot(metadatas, workspace)
            if latest_snapshot is not None:
                return latest_snapshot
            return _computelatestsnapshot(_getsnapshotbucket(metadatas, workspace))
        return ml.get(LATESTSNAPSHOT)
    return repoorml.get(LATESTSNAPSHOT)


@perftrace.tracefunc("Snapshot metalog store")
def storelatest(
    repo,
    snapshot,
    bubble,
    bubble_expiration_timestamp=None,
    author=None,
    labels=None,
    agent_id=None,
    reason=None,
) -> None:
    """Store latest snapshot and its bubble metadata in metalog.

    Call this inside repo.transaction() to write changes to disk.

    Args:
        repo: Repository instance
        snapshot: Changeset ID (binary)
        bubble: Bubble ID to store in metadata
        bubble_expiration_timestamp: Optional expiration timestamp for the bubble
        author: Optional snapshot author
        labels: Optional list of snapshot labels
        agent_id: Optional agent identifier
        reason: Optional snapshot creation reason
    """
    assert repo.currenttransaction()
    ml = repo.metalog()
    if snapshot is None:
        return

    workspace = _currentworkspace(repo)
    metadatas = readmetadatas(ml)
    _setlatestsnapshot(ml, metadatas, workspace, snapshot)

    if bubble is not None:
        metadata = SnapshotMetadata(bubble=bubble, created_at=time.time())
        if bubble_expiration_timestamp is not None:
            metadata["bubble_expiration_timestamp"] = bubble_expiration_timestamp
        if author is not None:
            metadata["author"] = author
        if labels:
            metadata["labels"] = list(labels)
        if agent_id is not None:
            metadata["agent_id"] = agent_id
        if reason is not None:
            metadata["reason"] = reason
        _storesnapshotmetadata(metadatas, workspace, snapshot, metadata)

    if metadatas:
        ml.set(SNAPSHOT_METADATA, serde.cbor_dumps(metadatas))


# CRUD operations for snapshot metadata


@perftrace.tracefunc("Read snapshot metadatas")
def readmetadatas(ml) -> SnapshotMetadatas:
    """
    Read all snapshot metadatas from metalog.

    Args:
        ml: Metalog instance

    Returns:
        SnapshotMetadatas: Container with all snapshot metadata, empty if not found or corrupted
    """
    data = ml.get(SNAPSHOT_METADATA)
    if data is not None:
        try:
            return serde.cbor_loads(data)
        except Exception:
            # Return empty metadatas if corrupted
            return {}
    return {}


def _evictoldentries(snapshots: Dict[bytes, SnapshotMetadata]) -> Dict[bytes, SnapshotMetadata]:
    """
    Evict old entries to keep metadata size bounded using a two-threshold approach.

    This implements a time-based eviction strategy with hysteresis:
    - When we reach EVICTION_THRESHOLD entries, we evict down to EVICTION_TARGET
    - This avoids frequent evictions when entries are added/removed around the threshold
    - Keeps the most recently created entries based on the created_at timestamp

    Args:
        snapshots: Snapshot metadata mapping
    """
    if len(snapshots) <= EVICTION_THRESHOLD:
        return snapshots

    sorted_items = sorted(
        snapshots.items(), key=lambda item: item[1].get("created_at", 0)
    )
    keep_items = sorted_items[-EVICTION_TARGET:]
    return dict(keep_items)


def _storesnapshotmetadata(
    metadatas: SnapshotMetadatas,
    workspace: Optional[str],
    cs_id: bytes,
    metadata: SnapshotMetadata,
) -> None:
    snapshots = _getsnapshotbucket(metadatas, workspace)

    if "created_at" not in metadata:
        metadata = dict(metadata)
        metadata["created_at"] = time.time()

    snapshots[cs_id] = metadata
    _setsnapshotbucket(metadatas, workspace, _evictoldentries(snapshots))


@perftrace.tracefunc("Store snapshot metadata")
def storesnapshotmetadata(repo, cs_id: bytes, metadata: SnapshotMetadata) -> None:
    """
    Store or update metadata for a specific snapshot/changeset.

    Must be called within a repository transaction.
    """
    assert repo.currenttransaction(), "Must be called within a transaction"
    ml = repo.metalog()
    metadatas = readmetadatas(ml)
    _storesnapshotmetadata(metadatas, _currentworkspace(repo), cs_id, metadata)
    ml.set(SNAPSHOT_METADATA, serde.cbor_dumps(metadatas))


@perftrace.tracefunc("Get snapshot metadata")
def getsnapshotmetadata(repoorml, cs_id: str) -> Optional[SnapshotMetadata]:
    """Get metadata for a specific changeset ID."""
    if hasattr(repoorml, "metalog"):
        metadatas = readmetadatas(repoorml.metalog())
        workspace = _currentworkspace(repoorml)
    else:
        metadatas = readmetadatas(repoorml)
        workspace = None
    snapshots = _getsnapshotbucket(metadatas, workspace)
    cs_id_bytes = bytes.fromhex(cs_id)
    return snapshots.get(cs_id_bytes)


@perftrace.tracefunc("Get current snapshot metadatas")
def getsnapshotmetadatas(repo) -> Dict[bytes, SnapshotMetadata]:
    return _getsnapshotbucket(readmetadatas(repo.metalog()), _currentworkspace(repo))


@perftrace.tracefunc("Get changeset ID to bubble mapping")
def getcsidbubblemapping(repoorml, cs_id: str) -> Optional[int]:
    metadata = getsnapshotmetadata(repoorml, cs_id)
    if metadata:
        return metadata.get("bubble")
    return None


@perftrace.tracefunc("Get latest bubble")
def fetchlatestbubble(repoorml) -> Optional[int]:
    latest_snapshot = fetchlatestsnapshot(repoorml)
    if latest_snapshot is None:
        return None
    return getcsidbubblemapping(repoorml, latest_snapshot.hex())


@perftrace.tracefunc("Delete snapshot metadata")
def deletesnapshotmetadata(repo, cs_id: str) -> bool:
    """Delete metadata for a specific changeset."""
    assert repo.currenttransaction(), "Must be called within a transaction"
    ml = repo.metalog()
    workspace = _currentworkspace(repo)
    metadatas = readmetadatas(ml)
    snapshots = _getsnapshotbucket(metadatas, workspace)

    cs_id_bytes = bytes.fromhex(csid := cs_id)
    if cs_id_bytes not in snapshots:
        return False

    del snapshots[cs_id_bytes]
    _setsnapshotbucket(metadatas, workspace, snapshots)

    if fetchlatestsnapshot(repo) == cs_id_bytes:
        _setlatestsnapshot(ml, metadatas, workspace, _computelatestsnapshot(snapshots))

    if metadatas:
        ml.set(SNAPSHOT_METADATA, serde.cbor_dumps(metadatas))
    else:
        ml.remove(SNAPSHOT_METADATA)
    return True
