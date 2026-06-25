#modern-config-incompatible

#require no-eden


  $ configure dummyssh
  $ enable commitcloud snapshot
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

Monkeypatch snapshot restore so this test only validates cloud command selection and passthrough
  $ cat > $TESTTMP/cloud_restore_snapshot_stub.py <<'EOF'
  > from sapling.ext.commitcloud import commands as commitcloudcommands
  > from sapling.ext.snapshot import update as snapshotupdate
  > def _extend_stub(ui, repo, snapshot):
  >     ui.write(
  >         "stub-extend snapshot=%s bubble=%s\n"
  >         % (snapshot.get("commit"), snapshot.get("bubble_id"))
  >     )
  > def _stub(ui, repo, csid, clean=False):
  >     ui.write("stub-restore snapshot=%s clean=%s\n" % (csid, bool(clean)))
  > commitcloudcommands._extendworkspacesnapshotbubble = _extend_stub
  > snapshotupdate.update = _stub
  > EOF

Helper controller commands
  $ cat > $TESTTMP/controller_ok.sh <<'EOF'
  > #!/bin/sh
  > printf 'controller-ok\n'
  > exit 0
  > EOF
  $ chmod +x $TESTTMP/controller_ok.sh
  $ cat > $TESTTMP/controller_fail.sh <<'EOF'
  > #!/bin/sh
  > printf 'controller-fail\n'
  > exit 17
  > EOF
  $ chmod +x $TESTTMP/controller_fail.sh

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

Clone the server and join commit cloud
  $ hg clone ssh://user@dummy/server client -q
  $ cd client
  $ cat ../shared.rc >> .hg/hgrc
  $ cat >> .hg/hgrc <<EOF
  > [extensions]
  > cloud_restore_snapshot_stub = $TESTTMP/cloud_restore_snapshot_stub.py
  > EOF
  $ hg cloud join -q

Publish a fake local snapshot into the workspace
  $ hg debugpython -- $TESTTMP/store_snapshot.py 1111111111111111111111111111111111111111 101 agent-one baseline,ready agent/one checkpoint
  $ hg debugpython -- $TESTTMP/store_snapshot.py 2222222222222222222222222222222222222222 202 agent-two latest,ready agent/two second-checkpoint
  $ hg cloud sync -q

Cloud restore falls back to the latest workspace snapshot when no target is pinned
  $ hg cloud restore-snapshot > $TESTTMP/cloud-restore-latest-command.out 2>&1
  $ grep '^stub-extend ' $TESTTMP/cloud-restore-latest-command.out
  stub-extend snapshot=2222222222222222222222222222222222222222 bubble=202
  $ grep '^stub-restore ' $TESTTMP/cloud-restore-latest-command.out
  stub-restore snapshot=2222222222222222222222222222222222222222 clean=False
  $ hg cloud status > $TESTTMP/cloud-info-restore-latest.out
  $ grep '^Last Materialized Snapshot:' $TESTTMP/cloud-info-restore-latest.out
  Last Materialized Snapshot: 2222222222222222222222222222222222222222
  $ grep '^Last Materialized At:' $TESTTMP/cloud-info-restore-latest.out
  Last Materialized At: * (glob)

Cloud snapshot target can pin an older workspace snapshot and is visible in workspace info
  $ hg cloud set-snapshot 1111111111111111111111111111111111111111
  commitcloud: updating the snapshot target for the 'user/test/default' workspace for the 'server' repo
  commitcloud: workspace user/test/default snapshot target updated for the 'server' repo
  Workspace Name: user/test/default
  Workspace State: active
  Workspace Version: * (glob)
  Workspace Snapshot Target: 1111111111111111111111111111111111111111
  Last Materialized Snapshot: 2222222222222222222222222222222222222222
  Last Materialized At: * (glob)
  $ hg cloud status > $TESTTMP/cloud-info-with-target.out
  $ grep '^Workspace Snapshot Target:' $TESTTMP/cloud-info-with-target.out
  Workspace Snapshot Target: 1111111111111111111111111111111111111111

Pinned snapshot targets drive the default restore selection
  $ hg cloud restore-snapshot 2>&1 | grep '^stub-restore '
  stub-restore snapshot=1111111111111111111111111111111111111111 clean=False
  $ hg cloud status > $TESTTMP/cloud-info-restore-pinned.out
  $ grep '^Last Materialized Snapshot:' $TESTTMP/cloud-info-restore-pinned.out
  Last Materialized Snapshot: 1111111111111111111111111111111111111111

Setting the snapshot target with no explicit id picks the latest workspace snapshot
  $ hg cloud set-snapshot
  commitcloud: updating the snapshot target for the 'user/test/default' workspace for the 'server' repo
  commitcloud: workspace user/test/default snapshot target updated for the 'server' repo
  Workspace Name: user/test/default
  Workspace State: active
  Workspace Version: * (glob)
  Workspace Snapshot Target: 2222222222222222222222222222222222222222
  Last Materialized Snapshot: 1111111111111111111111111111111111111111
  Last Materialized At: * (glob)
  $ hg cloud restore-snapshot 2>&1 | grep '^stub-restore '
  stub-restore snapshot=2222222222222222222222222222222222222222 clean=False

Clearing the workspace snapshot target falls back to the latest workspace snapshot
  $ hg cloud set-snapshot --clear
  commitcloud: updating the snapshot target for the 'user/test/default' workspace for the 'server' repo
  commitcloud: workspace user/test/default snapshot target updated for the 'server' repo
  Workspace Name: user/test/default
  Workspace State: active
  Workspace Version: * (glob)
  Last Materialized Snapshot: 2222222222222222222222222222222222222222
  Last Materialized At: * (glob)
  $ hg cloud status > $TESTTMP/cloud-info-cleared-target.out
  $ grep '^Workspace Snapshot Target:' $TESTTMP/cloud-info-cleared-target.out
  [1]
  $ hg cloud restore-snapshot 2>&1 | grep '^stub-restore '
  stub-restore snapshot=2222222222222222222222222222222222222222 clean=False

Materialize can pin a selected snapshot before restoring it
  $ hg cloud materialize 1111111111111111111111111111111111111111 --pin 2>&1 | grep '^stub-restore '
  stub-restore snapshot=1111111111111111111111111111111111111111 clean=False
  $ hg cloud status > $TESTTMP/cloud-info-materialize-pinned.out
  $ grep '^Workspace Snapshot Target:' $TESTTMP/cloud-info-materialize-pinned.out
  Workspace Snapshot Target: 1111111111111111111111111111111111111111
  $ grep '^Last Materialized Snapshot:' $TESTTMP/cloud-info-materialize-pinned.out
  Last Materialized Snapshot: 1111111111111111111111111111111111111111

Materialize can ignore the pinned target, pick the latest snapshot, and pin that result
  $ hg cloud materialize --latest --pin 2>&1 | grep '^stub-restore '
  stub-restore snapshot=2222222222222222222222222222222222222222 clean=False
  $ hg cloud status > $TESTTMP/cloud-info-materialize-latest.out
  $ grep '^Workspace Snapshot Target:' $TESTTMP/cloud-info-materialize-latest.out
  Workspace Snapshot Target: 2222222222222222222222222222222222222222
  $ grep '^Last Materialized Snapshot:' $TESTTMP/cloud-info-materialize-latest.out
  Last Materialized Snapshot: 2222222222222222222222222222222222222222

Materialize can reserve allocator metadata inline before restoring the selected snapshot
  $ hg cloud materialize --allocate --holder controller/worker --ttl-seconds 300 --agent-id agent/controller --policy-label warm --latest > $TESTTMP/cloud-info-materialize-allocated-command.out 2>&1
  $ grep '^stub-extend ' $TESTTMP/cloud-info-materialize-allocated-command.out
  stub-extend snapshot=2222222222222222222222222222222222222222 bubble=202
  $ grep '^stub-restore ' $TESTTMP/cloud-info-materialize-allocated-command.out
  stub-restore snapshot=2222222222222222222222222222222222222222 clean=False
  $ hg cloud status > $TESTTMP/cloud-info-materialize-allocated.out
  $ grep '^Lease:' $TESTTMP/cloud-info-materialize-allocated.out
  Lease: controller/worker until * (glob)
  $ grep '^Workspace Agent:' $TESTTMP/cloud-info-materialize-allocated.out
  Workspace Agent: agent/controller
  $ grep '^Workspace Policy Labels:' $TESTTMP/cloud-info-materialize-allocated.out
  Workspace Policy Labels: warm
  $ grep '^Last Materialized Snapshot:' $TESTTMP/cloud-info-materialize-allocated.out
  Last Materialized Snapshot: 2222222222222222222222222222222222222222

Explicit restore passes the selected id and the clean flag through
  $ hg cloud restore-snapshot 1111111111111111111111111111111111111111 --clean 2>&1 | grep '^stub-restore '
  stub-restore snapshot=1111111111111111111111111111111111111111 clean=True

Execution results default to the last materialized snapshot
  $ hg cloud record-result --kind build --status passed
  commitcloud: recording build=passed for snapshot 1111111111111111111111111111111111111111 in the 'user/test/default' workspace for the 'server' repo
  commitcloud: workspace user/test/default execution result updated for the 'server' repo
  Workspace Name: user/test/default
  Workspace State: active
  Workspace Version: * (glob)
  Lease Holder: controller/worker until * (glob)
  Workspace Agent: agent/controller
  Workspace Policy Labels: warm
  Workspace Snapshot Target: 2222222222222222222222222222222222222222
  Last Materialized Snapshot: 1111111111111111111111111111111111111111
  Last Materialized At: * (glob)
  Last Materialized By: controller/worker
  Last Execution Snapshot: 1111111111111111111111111111111111111111
  Last Execution Kind: build
  Last Execution Status: passed
  Last Execution At: * (glob)
  Last Execution By: controller/worker
  $ hg cloud status > $TESTTMP/cloud-info-record-result-default.out
  $ grep '^Last Execution Snapshot:' $TESTTMP/cloud-info-record-result-default.out
  Last Execution Snapshot: 1111111111111111111111111111111111111111
  $ grep '^Last Execution Kind:' $TESTTMP/cloud-info-record-result-default.out
  Last Execution Kind: build
  $ grep '^Last Execution Status:' $TESTTMP/cloud-info-record-result-default.out
  Last Execution Status: passed

Execution results can target an explicit workspace snapshot
  $ hg cloud record-result 2222222222222222222222222222222222222222 --kind test --status failed
  commitcloud: recording test=failed for snapshot 2222222222222222222222222222222222222222 in the 'user/test/default' workspace for the 'server' repo
  commitcloud: workspace user/test/default execution result updated for the 'server' repo
  Workspace Name: user/test/default
  Workspace State: active
  Workspace Version: * (glob)
  Lease Holder: controller/worker until * (glob)
  Workspace Agent: agent/controller
  Workspace Policy Labels: warm
  Workspace Snapshot Target: 2222222222222222222222222222222222222222
  Last Materialized Snapshot: 1111111111111111111111111111111111111111
  Last Materialized At: * (glob)
  Last Materialized By: controller/worker
  Last Execution Snapshot: 2222222222222222222222222222222222222222
  Last Execution Kind: test
  Last Execution Status: failed
  Last Execution At: * (glob)
  Last Execution By: controller/worker
  $ hg cloud status > $TESTTMP/cloud-info-record-result-explicit.out
  $ grep '^Last Execution Snapshot:' $TESTTMP/cloud-info-record-result-explicit.out
  Last Execution Snapshot: 2222222222222222222222222222222222222222
  $ grep '^Last Execution Kind:' $TESTTMP/cloud-info-record-result-explicit.out
  Last Execution Kind: test
  $ grep '^Last Execution Status:' $TESTTMP/cloud-info-record-result-explicit.out
  Last Execution Status: failed

Execution results can be cleared
  $ hg cloud record-result --clear
  commitcloud: clearing the recorded execution result for the 'user/test/default' workspace for the 'server' repo
  commitcloud: workspace user/test/default execution result cleared for the 'server' repo
  Workspace Name: user/test/default
  Workspace State: active
  Workspace Version: * (glob)
  Lease Holder: controller/worker until * (glob)
  Workspace Agent: agent/controller
  Workspace Policy Labels: warm
  Workspace Snapshot Target: 2222222222222222222222222222222222222222
  Last Materialized Snapshot: 1111111111111111111111111111111111111111
  Last Materialized At: * (glob)
  Last Materialized By: controller/worker
  $ hg cloud status > $TESTTMP/cloud-info-record-result-cleared.out
  $ grep '^Last Execution Snapshot:' $TESTTMP/cloud-info-record-result-cleared.out
  [1]

Finalize can record an execution result and release the workspace lease
  $ hg cloud finalize --holder controller/worker --kind build --status passed > $TESTTMP/cloud-info-finalize.out
  $ head -n 3 $TESTTMP/cloud-info-finalize.out
  commitcloud: finalizing snapshot 1111111111111111111111111111111111111111 with build=passed in the 'user/test/default' workspace for the 'server' repo
  commitcloud: workspace user/test/default execution result updated for the 'server' repo
  commitcloud: workspace user/test/default lease released for controller/worker
  $ hg cloud status > $TESTTMP/cloud-info-after-finalize.out
  $ grep '^Lease:' $TESTTMP/cloud-info-after-finalize.out
  [1]
  $ grep '^Last Execution Snapshot:' $TESTTMP/cloud-info-after-finalize.out
  Last Execution Snapshot: 1111111111111111111111111111111111111111
  $ grep '^Last Execution Kind:' $TESTTMP/cloud-info-after-finalize.out
  Last Execution Kind: build
  $ grep '^Last Execution Status:' $TESTTMP/cloud-info-after-finalize.out
  Last Execution Status: passed
  $ grep '^Last Execution By:' $TESTTMP/cloud-info-after-finalize.out
  Last Execution By: controller/worker

Finalize rejects a holder mismatch before mutating execution metadata
  $ hg cloud claim --holder other/worker --ttl-seconds 300
  commitcloud: workspace user/test/default is now leased by other/worker until * (glob)
  $ hg cloud finalize --holder controller/worker --kind test --status failed
  abort: workspace user/test/default is leased by other/worker, not controller/worker
  [255]
  $ hg cloud status > $TESTTMP/cloud-info-after-finalize-wrong-holder.out
  $ grep '^Lease:' $TESTTMP/cloud-info-after-finalize-wrong-holder.out
  Lease: other/worker until * (glob)
  $ grep '^Last Execution Status:' $TESTTMP/cloud-info-after-finalize-wrong-holder.out
  Last Execution Status: passed
  $ grep '^Last Execution By:' $TESTTMP/cloud-info-after-finalize-wrong-holder.out
  Last Execution By: controller/worker
  $ hg cloud release --holder other/worker
  commitcloud: workspace user/test/default lease released for other/worker

Run-command cleanly materializes, records success, and releases the lease in one flow
  $ hg cloud run-command --allocate --holder controller/worker --ttl-seconds 300 --agent-id agent/controller --policy-label warm --kind build --latest -- $TESTTMP/controller_ok.sh > $TESTTMP/cloud-info-run-command-pass.out
  $ grep '^stub-extend ' $TESTTMP/cloud-info-run-command-pass.out
  stub-extend snapshot=2222222222222222222222222222222222222222 bubble=202
  $ grep '^stub-restore ' $TESTTMP/cloud-info-run-command-pass.out
  stub-restore snapshot=2222222222222222222222222222222222222222 clean=True
  $ grep '^Last Execution Status:' $TESTTMP/cloud-info-run-command-pass.out
  Last Execution Status: passed
  $ hg cloud status > $TESTTMP/cloud-info-after-run-command-pass.out
  $ grep '^Lease:' $TESTTMP/cloud-info-after-run-command-pass.out
  [1]
  $ grep '^Last Execution Snapshot:' $TESTTMP/cloud-info-after-run-command-pass.out
  Last Execution Snapshot: 2222222222222222222222222222222222222222
  $ grep '^Last Execution Kind:' $TESTTMP/cloud-info-after-run-command-pass.out
  Last Execution Kind: build
  $ grep '^Last Execution Status:' $TESTTMP/cloud-info-after-run-command-pass.out
  Last Execution Status: passed

Run-command records failure and still releases the lease on non-zero exit
  $ hg cloud run-command --allocate --holder controller/worker --ttl-seconds 300 --kind test --snapshot 1111111111111111111111111111111111111111 -- $TESTTMP/controller_fail.sh > $TESTTMP/cloud-info-run-command-fail.out
  [17]
  $ grep '^stub-restore ' $TESTTMP/cloud-info-run-command-fail.out
  stub-restore snapshot=1111111111111111111111111111111111111111 clean=True
  $ grep '^Last Execution Status:' $TESTTMP/cloud-info-run-command-fail.out
  Last Execution Status: failed
  $ hg cloud status > $TESTTMP/cloud-info-after-run-command-fail.out
  $ grep '^Lease:' $TESTTMP/cloud-info-after-run-command-fail.out
  [1]
  $ grep '^Last Execution Snapshot:' $TESTTMP/cloud-info-after-run-command-fail.out
  Last Execution Snapshot: 1111111111111111111111111111111111111111
  $ grep '^Last Execution Kind:' $TESTTMP/cloud-info-after-run-command-fail.out
  Last Execution Kind: test
  $ grep '^Last Execution Status:' $TESTTMP/cloud-info-after-run-command-fail.out
  Last Execution Status: failed

Unknown snapshot refs are rejected for the selected workspace
  $ hg cloud restore-snapshot 3333333333333333333333333333333333333333
  abort: unknown snapshot ref 3333333333333333333333333333333333333333 for workspace user/test/default
  [255]

Run-command setup failures release the transient lease before the command ever starts
  $ hg cloud join --switch -w empty_run_command --create -q
  $ hg cloud run-command --allocate --holder controller/worker --ttl-seconds 300 --kind build --latest -- $TESTTMP/controller_ok.sh
  commitcloud: allocating the 'user/test/empty_run_command' workspace for the 'server' repo
  commitcloud: workspace user/test/empty_run_command is ready for the 'server' repo
  commitcloud: workspace user/test/empty_run_command lease released for controller/worker
  abort: no snapshot refs found for workspace user/test/empty_run_command
  [255]
  $ hg cloud status > $TESTTMP/cloud-info-run-command-setup-fail.out
  $ grep '^Lease:' $TESTTMP/cloud-info-run-command-setup-fail.out
  [1]

Materialize setup failures release the transient lease before restore starts
  $ hg cloud materialize --allocate --holder controller/worker --ttl-seconds 300 --latest
  commitcloud: allocating the 'user/test/empty_run_command' workspace for the 'server' repo
  commitcloud: workspace user/test/empty_run_command is ready for the 'server' repo
  commitcloud: workspace user/test/empty_run_command lease released for controller/worker
  abort: no snapshot refs found for workspace user/test/empty_run_command
  [255]
  $ hg cloud status > $TESTTMP/cloud-info-materialize-setup-fail.out
  $ grep '^Lease:' $TESTTMP/cloud-info-materialize-setup-fail.out
  [1]
