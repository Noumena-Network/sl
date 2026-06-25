#modern-config-incompatible

#require no-eden


  $ configure dummyssh
  $ enable commitcloud
  $ setconfig infinitepush.branchpattern="re:scratch/.*"
  $ setconfig commitcloud.hostname=testhost

  $ newserver server
  $ echo base > base
  $ hg commit -Aqm base
  $ cd ..

Make shared part of config
  $ cat >> shared.rc << EOF
  > [commitcloud]
  > servicetype = local
  > servicelocation = $TESTTMP
  > EOF

Helper to store a fake local snapshot id in metalog
  $ cat > $TESTTMP/store_snapshot.py <<EOF
  > import time
  > import sys
  > from bindings import serde
  > from sapling import hg
  > from sapling import ui as uimod
  > from sapling.ext.snapshot import metalog as snapshotmetalog
  > ui = uimod.ui.load()
  > repo = hg.repository(ui, ".")
  > csid = bytes.fromhex(sys.argv[1])
  > bubble = int(sys.argv[2])
  > author = sys.argv[3]
  > labels = [label for label in sys.argv[4].split(",") if label]
  > agent_id = sys.argv[5]
  > reason = sys.argv[6]
  > metadata = snapshotmetalog.SnapshotMetadata(bubble=bubble, created_at=time.time())
  > metadata["author"] = author
  > metadata["labels"] = labels
  > metadata["agent_id"] = agent_id
  > metadata["reason"] = reason
  > with repo.lock():
  >     ml = repo.metalog()
  >     metadatas = snapshotmetalog.readmetadatas(ml)
  >     workspace = snapshotmetalog._currentworkspace(repo)
  >     snapshotmetalog._setlatestsnapshot(ml, metadatas, workspace, csid)
  >     snapshotmetalog._storesnapshotmetadata(metadatas, workspace, csid, metadata)
  >     ml.set(snapshotmetalog.SNAPSHOT_METADATA, serde.cbor_dumps(metadatas))
  >     ml.commit("snapshot test helper\n")
  > EOF

Helper to print snapshots tracked in local commitcloud sync state
  $ cat > $TESTTMP/print_sync_snapshots.py <<EOF
  > from sapling import hg
  > from sapling import ui as uimod
  > from sapling.ext.commitcloud import syncstate, workspace
  > ui = uimod.ui.load()
  > ui.setconfig("format", "use-eager-repo", "False")
  > repo = hg.repository(ui, ".")
  > state = syncstate.SyncState(repo, workspace.currentworkspace(repo))
  > for snapshot in sorted(state.snapshots, key=lambda s: s["commit"]):
  >     labels = ",".join(snapshot.get("labels", []))
  >     print("%s bubble=%s author=%s agent=%s reason=%s labels=%s" % (snapshot["commit"], snapshot.get("bubble_id"), snapshot.get("author"), snapshot.get("agent_id"), snapshot.get("reason"), labels))
  > EOF

Helper to print snapshots stored by the local commitcloud service
  $ cat > $TESTTMP/print_service_snapshots.py <<EOF
  > import json
  > import os
  > path = os.path.join(os.environ["TESTTMP"], "commitcloudservicedb")
  > data = json.load(open(path))
  > for snapshot in sorted(data.get("snapshots", []), key=lambda s: s["commit"]):
  >     labels = ",".join(snapshot.get("labels", []))
  >     print("%s bubble=%s author=%s agent=%s reason=%s labels=%s" % (snapshot["commit"], snapshot.get("bubble_id"), snapshot.get("author"), snapshot.get("agent_id"), snapshot.get("reason"), labels))
  > EOF

Make the first clone of the server
  $ hg clone ssh://user@dummy/server client1 -q
  $ cd client1
  $ cat ../shared.rc >> .hg/hgrc
  $ hg cloud join -q
  $ cd ..

Make the second clone of the server
  $ hg clone ssh://user@dummy/server client2 -q
  $ cd client2
  $ cat ../shared.rc >> .hg/hgrc
  $ hg cloud join -q
  $ cd ..

Client1 publishes its local snapshot into the workspace
  $ cd client1
  $ hg debugpython -- $TESTTMP/store_snapshot.py 1111111111111111111111111111111111111111 101 agent-one baseline,ready agent/one checkpoint
  $ hg cloud sync -q
  $ python $TESTTMP/print_service_snapshots.py
  1111111111111111111111111111111111111111 bubble=101 author=agent-one agent=agent/one reason=checkpoint labels=baseline,ready
  $ cd ..

Client2 learns about the workspace snapshot via cloud sync
  $ cd client2
  $ hg cloud sync -q
  $ hg cloud status | grep '^Last Sync Snapshots: 1$'
  Last Sync Snapshots: 1
  $ hg cloud snapshots -T '{commit} {bubble_id} {author} {agent_id} {reason} {labels_csv}\n'
  1111111111111111111111111111111111111111 101 agent-one agent/one checkpoint baseline,ready
  $ hg debugpython -- $TESTTMP/print_sync_snapshots.py
  1111111111111111111111111111111111111111 bubble=101 author=agent-one agent=agent/one reason=checkpoint labels=baseline,ready

Client2 adds another snapshot and syncs it
  $ hg debugpython -- $TESTTMP/store_snapshot.py 2222222222222222222222222222222222222222 202 agent-two candidate agent/two verify
  $ hg cloud sync -q
  $ python $TESTTMP/print_service_snapshots.py
  1111111111111111111111111111111111111111 bubble=101 author=agent-one agent=agent/one reason=checkpoint labels=baseline,ready
  2222222222222222222222222222222222222222 bubble=202 author=agent-two agent=agent/two reason=verify labels=candidate
  $ cd ..

Client1 sees both snapshots after sync, and its local-only view does not delete client2's snapshot
  $ cd client1
  $ hg cloud sync -q
  $ hg cloud status | grep '^Last Sync Snapshots: 2$'
  Last Sync Snapshots: 2
  $ hg cloud snapshots -l 1 -T '{commit}\n'
  2222222222222222222222222222222222222222
  $ hg cloud snapshots -T '{commit} {bubble_id} {author} {agent_id} {reason} {labels_csv}\n'
  2222222222222222222222222222222222222222 202 agent-two agent/two verify candidate
  1111111111111111111111111111111111111111 101 agent-one agent/one checkpoint baseline,ready
  $ hg debugpython -- $TESTTMP/print_sync_snapshots.py
  1111111111111111111111111111111111111111 bubble=101 author=agent-one agent=agent/one reason=checkpoint labels=baseline,ready
  2222222222222222222222222222222222222222 bubble=202 author=agent-two agent=agent/two reason=verify labels=candidate
  $ python $TESTTMP/print_service_snapshots.py
  1111111111111111111111111111111111111111 bubble=101 author=agent-one agent=agent/one reason=checkpoint labels=baseline,ready
  2222222222222222222222222222222222222222 bubble=202 author=agent-two agent=agent/two reason=verify labels=candidate
