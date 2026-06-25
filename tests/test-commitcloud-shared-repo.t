#require no-eden

# Copyright (c) Meta Platforms, Inc. and affiliates.
#
# This software may be used and distributed according to the terms of the
# GNU General Public License version 2 or any later version.

  $ eagerepo
  $ enable commitcloud share snapshot
  $ setconfig commitcloud.servicetype=local commitcloud.servicelocation=$TESTTMP commitcloud.subscription_enabled=true
Don't try connecting to the real hosts's scm_daemon.
  $ setconfig commitcloud.scm_daemon_tcp_port=-1

  $ newclientrepo source
  $ cd
  $ hg share -q source dest1
  $ hg share -q source dest2

  $ hg -R dest1 cloud join --debug
  commitcloud: this repository is now connected to the 'user/test/default' workspace for the 'source_server' repo
  commitcloud: synchronizing 'source_server' with 'user/test/default'
  commitcloud: nothing to upload
  commitcloud local service: get_references for current version 0
  commitcloud local service: get_references for current version 0
  commitcloud local service: update_references to 1 (0 heads, 0 bookmarks, 0 remote bookmarks, 0 snapshots)
  commitcloud: commits synchronized
  finished in * sec (glob)
  commitcloud: check: writing subscription 64aa09a91f6137d4222cd4d932e7c9d2

  $ hg -R dest2 cloud join --debug
  commitcloud: this repository is now connected to the 'user/test/default' workspace for the 'source_server' repo
  commitcloud: synchronizing 'source_server' with 'user/test/default'
  commitcloud: nothing to upload
  commitcloud local service: get_references for current version 1
  commitcloud local service: get_references for versions from 0 to 1
  commitcloud: commits synchronized
  finished in * sec (glob)

Verify we only have a single subscription written out:
  $ cat .commitcloud/joined/*
  [commitcloud]
  workspace=user/test/default
  repo_name=source_server
  repo_root=$TESTTMP/source/.hg

Helper to store a fake local snapshot id in the shared metalog
  $ cat > $TESTTMP/store_shared_snapshot.py <<EOF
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

Shared checkouts can keep distinct active workspaces even though they share the backing repo:
  $ hg -R dest2 cloud switch -w berry --create -q
  $ hg -R dest1 cloud status | grep '^Raw Workspace Name:'
  Raw Workspace Name: user/test/default
  $ hg -R dest2 cloud status | grep '^Raw Workspace Name:'
  Raw Workspace Name: user/test/berry

Simulate an old subscription entry for the non-shared dest1/.hg path:
  $ echo whatever > .commitcloud/joined/b9a9896242218b02f0c4c98819375e4d

Old subscriptions are cleaned up automatically:
  $ hg -R dest1 cloud sync --debug
  commitcloud: synchronizing 'source_server' with 'user/test/default'
  commitcloud: nothing to upload
  commitcloud local service: get_references for versions from 0 to 1
  commitcloud: commits synchronized
  finished in * sec (glob)
  commitcloud: check: writing subscription 64aa09a91f6137d4222cd4d932e7c9d2

  $ ls ~/.commitcloud/joined | wc -l
  3
  $ cat ~/.commitcloud/joined/* | grep '^workspace=' | sort
  workspace=user/test/berry
  workspace=user/test/default
  $ cat ~/.commitcloud/joined/* | grep '^repo_name=' | sort -u
  repo_name=source_server
  $ cat ~/.commitcloud/joined/* | grep '^repo_root=' | sort -u
  repo_root=$TESTTMP/source/.hg
  $ cat ~/.commitcloud/joined/* | grep '^whatever$' | wc -l
  1

Can leave:
  $ echo whatever > .commitcloud/joined/b9a9896242218b02f0c4c98819375e4d
  $ hg -R dest1 cloud leave --debug
  commitcloud: remove: cleaning up shared subscription 64aa09a91f6137d4222cd4d932e7c9d2
  commitcloud: this repository is now disconnected from the 'user/test/default' workspace

Deleted the old subscription for dest1, while the other shared checkout keeps its own subscription:
  $ ls ~/.commitcloud/joined | wc -l
  2
  $ cat ~/.commitcloud/joined/* | grep '^workspace='
  workspace=user/test/berry
  $ cat ~/.commitcloud/joined/* | grep '^whatever$' | wc -l
  1

Can rename:
  $ hg -R dest1 cloud join --create -w apple
  commitcloud: this repository is now connected to the 'user/test/apple' workspace for the 'source_server' repo
  commitcloud: synchronizing 'source_server' with 'user/test/apple'
  commitcloud: nothing to upload
  commitcloud: commits synchronized
  finished in * sec (glob)

The newly created workspace is visible immediately:
  $ hg -R dest1 cloud list
  commitcloud: searching workspaces for the 'source_server' repo
  the following commitcloud workspaces are available:
          default (version 1)
          berry (version 1)
          apple (connected) (version 1)
  run `hg cloud sl -w <workspace name>` to view the commits
  run `hg cloud switch -w <workspace name>` to switch to a different workspace

Write out old non-shared subscription file:
  $ echo whatever > .commitcloud/joined/e6b1156ad250e44b62e81726deb0ee83
  $ hg -R dest1 cloud rename -d banana
  commitcloud: synchronizing 'source_server' with 'user/test/apple'
  commitcloud: nothing to upload
  commitcloud: commits synchronized
  finished in * sec (glob)
  commitcloud: rename the 'user/test/apple' workspace to 'user/test/banana' for the repo 'source_server'
  commitcloud: rename successful

The renamed workspace keeps its own subscription while the other shared checkout stays on berry:
  $ cat ~/.commitcloud/joined/* | grep '^workspace=' | sort
  workspace=user/test/banana
  workspace=user/test/berry
  $ cat ~/.commitcloud/joined/* | grep '^repo_name=' | sort -u
  repo_name=source_server
  $ cat ~/.commitcloud/joined/* | grep '^repo_root=' | sort -u
  repo_root=$TESTTMP/source/.hg
  $ cat ~/.commitcloud/joined/* | grep '^whatever$' | wc -l
  2

Snapshots stay scoped to the active workspace even though the backing metalog is shared:
  $ cd dest1
  $ hg debugpython -- $TESTTMP/store_shared_snapshot.py 1111111111111111111111111111111111111111111111111111111111111111 101 agent-one baseline agent/one checkpoint
  $ hg cloud sync -q
  $ hg cloud status | grep '^Last Sync Snapshots: 1$'
  Last Sync Snapshots: 1
  $ hg cloud snapshots -T '{commit} {agent_id}\n'
  1111111111111111111111111111111111111111111111111111111111111111 agent/one

A different workspace on the same shared repo does not upload or inherit that snapshot:
  $ cd ../dest2
  $ hg cloud sync -q
  $ hg cloud status | grep '^Last Sync Snapshots: 0$'
  Last Sync Snapshots: 0
  $ hg cloud snapshots -T '{commit}\n' > $TESTTMP/dest2_snapshots.out
  $ wc -l < $TESTTMP/dest2_snapshots.out
  0

The second workspace can add its own snapshot without contaminating the first one:
  $ hg debugpython -- $TESTTMP/store_shared_snapshot.py 2222222222222222222222222222222222222222222222222222222222222222 202 agent-two candidate agent/two verify
  $ hg cloud sync -q
  $ hg cloud status | grep '^Last Sync Snapshots: 1$'
  Last Sync Snapshots: 1
  $ hg cloud snapshots -T '{commit} {agent_id}\n'
  2222222222222222222222222222222222222222222222222222222222222222 agent/two
  $ cd ../dest1
  $ hg cloud sync -q
  $ hg cloud status | grep '^Last Sync Snapshots: 1$'
  Last Sync Snapshots: 1
  $ hg cloud snapshots -T '{commit} {agent_id}\n'
  1111111111111111111111111111111111111111111111111111111111111111 agent/one
  $ cd ..

Run-command keeps materialization, execution, and checkout identity scoped to each active workspace:
  $ cat >> dest1/.hg/hgrc <<'EOF'
  > [ui]
  > username = runner/one
  > EOF
  $ cat >> dest2/.hg/hgrc <<'EOF'
  > [ui]
  > username = runner/two
  > EOF
  $ cat > $TESTTMP/controller_ok.sh <<'EOF'
  > #!/bin/sh
  > printf 'controller-ok\n'
  > exit 0
  > EOF
  $ chmod +x $TESTTMP/controller_ok.sh
  $ cd dest1
  $ hg cloud run-command --allocate --holder controller/one --ttl-seconds 300 --agent-id agent/one --policy-label warm --kind build --latest -- $TESTTMP/controller_ok.sh > $TESTTMP/dest1-run-command.out
  $ hg cloud status > $TESTTMP/dest1-cloud-status.out
  $ grep '^Last Materialized Snapshot:' $TESTTMP/dest1-cloud-status.out
  Last Materialized Snapshot: 1111111111111111111111111111111111111111111111111111111111111111
  $ grep '^Last Materialized Checkout Unixname:' $TESTTMP/dest1-cloud-status.out
  Last Materialized Checkout Unixname: runner/one
  $ grep '^Last Execution Snapshot:' $TESTTMP/dest1-cloud-status.out
  Last Execution Snapshot: 1111111111111111111111111111111111111111111111111111111111111111
  $ grep '^Last Execution Kind:' $TESTTMP/dest1-cloud-status.out
  Last Execution Kind: build
  $ grep '^Last Execution Status:' $TESTTMP/dest1-cloud-status.out
  Last Execution Status: passed
  $ cd ../dest2
  $ hg cloud status > $TESTTMP/dest2-cloud-status-before-run.out
  $ grep '^Last Execution Snapshot:' $TESTTMP/dest2-cloud-status-before-run.out || true
  $ hg cloud run-command --allocate --holder controller/two --ttl-seconds 300 --agent-id agent/two --policy-label warm --kind build --latest -- $TESTTMP/controller_ok.sh > $TESTTMP/dest2-run-command.out
  $ hg cloud status > $TESTTMP/dest2-cloud-status.out
  $ grep '^Last Materialized Snapshot:' $TESTTMP/dest2-cloud-status.out
  Last Materialized Snapshot: 2222222222222222222222222222222222222222222222222222222222222222
  $ grep '^Last Materialized Checkout Unixname:' $TESTTMP/dest2-cloud-status.out
  Last Materialized Checkout Unixname: runner/two
  $ grep '^Last Execution Snapshot:' $TESTTMP/dest2-cloud-status.out
  Last Execution Snapshot: 2222222222222222222222222222222222222222222222222222222222222222
  $ grep '^Last Execution Kind:' $TESTTMP/dest2-cloud-status.out
  Last Execution Kind: build
  $ grep '^Last Execution Status:' $TESTTMP/dest2-cloud-status.out
  Last Execution Status: passed
  $ cd ../dest1
  $ hg cloud status > $TESTTMP/dest1-cloud-status-after-dest2.out
  $ grep '^Last Materialized Snapshot:' $TESTTMP/dest1-cloud-status-after-dest2.out
  Last Materialized Snapshot: 1111111111111111111111111111111111111111111111111111111111111111
  $ grep '^Last Materialized Checkout Unixname:' $TESTTMP/dest1-cloud-status-after-dest2.out
  Last Materialized Checkout Unixname: runner/one
  $ grep '^Last Execution Snapshot:' $TESTTMP/dest1-cloud-status-after-dest2.out
  Last Execution Snapshot: 1111111111111111111111111111111111111111111111111111111111111111
  $ cd ..
