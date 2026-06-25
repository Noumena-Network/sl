#if osx
#require security no-eden
#else
#require no-eden
#endif
# Copyright (c) Meta Platforms, Inc. and affiliates.
#
# This software may be used and distributed according to the terms of the
# GNU General Public License version 2.

  $ eagerepo
  $ configure dummyssh
  $ enable commitcloud

  $ cat >> $HGRCPATH << EOF
  > [commitcloud]
  > hostname = testhost
  > servicetype = local
  > servicelocation = $TESTTMP
  > EOF

  $ setconfig 'remotefilelog.reponame=server'
  $ hg init server
  $ cd server
  $ cat >> .hg/hgrc << 'EOF'
  > [infinitepush]
  > server = yes
  > indextype = disk
  > storetype = disk
  > reponame = testrepo
  > EOF

  $ hg clone 'ssh://user@dummy/server' client -q
  $ cd client

  $ cat >> $TESTTMP/workspacesdata << 'EOF'
  > { "workspaces_data" : { "workspaces": [ { "name": "user/test/old", "archived": true, "version": 0 }, { "name": "user/test/default", "archived": false, "version": 0 }  ] } }
  > EOF

  $ hg cloud list
  commitcloud: searching workspaces for the 'server' repo
  the following commitcloud workspaces are available:
          default (version 0)
  run `hg cloud sl -w <workspace name>` to view the commits
  run `hg cloud switch -w <workspace name>` to switch to a different workspace
  run `hg cloud list --all` to list all workspaces, including deleted


  $ hg cloud list --all
  commitcloud: searching workspaces for the 'server' repo
  the following commitcloud workspaces are available:
          default (version 0)
          old (version 0) (archived)
  run `hg cloud sl -w <workspace name>` to view the commits
  run `hg cloud switch -w <workspace name>` to switch to a different workspace


  $ hg cloud delete -w default
  commitcloud: workspace user/test/default has been deleted


  $ hg cloud delete -w default_abc
  abort: unknown workspace: user/test/default_abc
  [255]


  $ hg cloud list --all
  commitcloud: searching workspaces for the 'server' repo
  the following commitcloud workspaces are available:
          old (version 0) (archived)
          default (version 1) (archived)
  run `hg cloud sl -w <workspace name>` to view the commits
  run `hg cloud switch -w <workspace name>` to switch to a different workspace


  $ hg cloud list
  commitcloud: searching workspaces for the 'server' repo
  no active workspaces found with the prefix user/test/


  $ hg cloud undelete -w default
  commitcloud: workspace user/test/default has been restored


  $ hg cloud list
  commitcloud: searching workspaces for the 'server' repo
  the following commitcloud workspaces are available:
          default (version 2)
  run `hg cloud sl -w <workspace name>` to view the commits
  run `hg cloud switch -w <workspace name>` to switch to a different workspace
  run `hg cloud list --all` to list all workspaces, including deleted


  $ hg cloud undelete -w old
  commitcloud: workspace user/test/old has been restored


  $ hg cloud list
  commitcloud: searching workspaces for the 'server' repo
  the following commitcloud workspaces are available:
          default (version 2)
          old (version 1)
  run `hg cloud sl -w <workspace name>` to view the commits
  run `hg cloud switch -w <workspace name>` to switch to a different workspace


  $ cat > $TESTTMP/workspacesdata << 'EOF'
  > { "workspaces_data" : { "workspaces": [
  >   { "name": "user/test/warm-free", "archived": false, "version": 3, "policy_labels": ["warm", "ci"], "snapshot_target": "1111111111111111111111111111111111111111111111111111111111111111", "last_materialized_snapshot": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "last_execution_snapshot": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "last_execution_kind": "build", "last_execution_status": "passed" },
  >   { "name": "user/test/warm-busy", "archived": false, "version": 4, "lease_holder": "agent/test/lease", "lease_expires_at": 4102444800, "agent_id": "agent/busy", "policy_labels": ["warm"], "snapshot_target": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", "last_materialized_snapshot": "1111111111111111111111111111111111111111111111111111111111111111", "last_execution_snapshot": "1111111111111111111111111111111111111111111111111111111111111111", "last_execution_kind": "test", "last_execution_status": "failed" },
  >   { "name": "user/test/cold-free", "archived": false, "version": 1, "agent_id": "agent/free", "policy_labels": ["cold"], "snapshot_target": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc", "last_materialized_snapshot": "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd" },
  >   { "name": "user/test/old-archived", "archived": true, "version": 7, "policy_labels": ["warm"] }
  > ] } }
  > EOF

  $ cat > $TESTTMP/checkoutlocationsusertestwarmfree << 'EOF'
  > [
  >   {
  >     "hostname": "host-z",
  >     "commit": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
  >     "checkout_path": "/tmp/warm-free/older/.hg",
  >     "shared_path": "/tmp/warm-free/older/.hg",
  >     "timestamp": 946684801,
  >     "unixname": "worker-z"
  >   },
  >   {
  >     "hostname": "host-a",
  >     "commit": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  >     "checkout_path": "/tmp/warm-free/newest/.hg",
  >     "shared_path": "/tmp/warm-free/newest/.hg",
  >     "timestamp": 946684803,
  >     "unixname": "worker-a"
  >   }
  > ]
  > EOF

  $ cat > $TESTTMP/checkoutlocationsusertestwarmbusy << 'EOF'
  > {
  >   "hostname": "host-b",
  >   "commit": "cccccccccccccccccccccccccccccccccccccccc",
  >   "checkout_path": "/tmp/warm-busy/.hg",
  >   "shared_path": "/tmp/warm-busy/.hg",
  >   "timestamp": 946684802,
  >   "unixname": "worker-b"
  > }
  > EOF

  $ hg cloud list --policy-label warm
  commitcloud: searching workspaces for the 'server' repo
  the following commitcloud workspaces are available:
          warm-free (version 3) (labels warm,ci)
          warm-busy (version 4) (leased by agent/test/lease until Fri Jan  1 00:00:00 2100) (agent agent/busy) (labels warm)
  run `hg cloud sl -w <workspace name>` to view the commits
  run `hg cloud switch -w <workspace name>` to switch to a different workspace
  run `hg cloud list --all` to list all workspaces, including deleted


  $ hg cloud list --available --policy-label warm
  commitcloud: searching workspaces for the 'server' repo
  the following commitcloud workspaces are available:
          warm-free (version 3) (labels warm,ci)
  run `hg cloud sl -w <workspace name>` to view the commits
  run `hg cloud switch -w <workspace name>` to switch to a different workspace
  $ hg cloud list --agent-id agent/free
  commitcloud: searching workspaces for the 'server' repo
  the following commitcloud workspaces are available:
          cold-free (version 1) (agent agent/free) (labels cold)
  run `hg cloud sl -w <workspace name>` to view the commits
  run `hg cloud switch -w <workspace name>` to switch to a different workspace
  $ hg cloud list --available --agent-id agent/busy
  commitcloud: searching workspaces for the 'server' repo
  no available workspaces found with the prefix user/test/

  $ hg cloud list --snapshot-target 1111111111111111111111111111111111111111111111111111111111111111
  commitcloud: searching workspaces for the 'server' repo
  the following commitcloud workspaces are available:
          warm-free (version 3) (labels warm,ci)
  run `hg cloud sl -w <workspace name>` to view the commits
  run `hg cloud switch -w <workspace name>` to switch to a different workspace

  $ hg cloud list --materialized-snapshot 1111111111111111111111111111111111111111111111111111111111111111
  commitcloud: searching workspaces for the 'server' repo
  the following commitcloud workspaces are available:
          warm-busy (version 4) (leased by agent/test/lease until Fri Jan  1 00:00:00 2100) (agent agent/busy) (labels warm)
  run `hg cloud sl -w <workspace name>` to view the commits
  run `hg cloud switch -w <workspace name>` to switch to a different workspace

  $ hg cloud list --execution-kind build
  commitcloud: searching workspaces for the 'server' repo
  the following commitcloud workspaces are available:
          warm-free (version 3) (labels warm,ci)
  run `hg cloud sl -w <workspace name>` to view the commits
  run `hg cloud switch -w <workspace name>` to switch to a different workspace

  $ hg cloud list --execution-status failed
  commitcloud: searching workspaces for the 'server' repo
  the following commitcloud workspaces are available:
          warm-busy (version 4) (leased by agent/test/lease until Fri Jan  1 00:00:00 2100) (agent agent/busy) (labels warm)
  run `hg cloud sl -w <workspace name>` to view the commits
  run `hg cloud switch -w <workspace name>` to switch to a different workspace

  $ hg cloud list --available --policy-label warm --checkout-hostname host-a
  commitcloud: searching workspaces for the 'server' repo
  the following commitcloud workspaces are available:
          warm-free (version 3) (labels warm,ci)
              last checkout: host-a /tmp/warm-free/newest/.hg (2 recorded) @ Sat Jan  1 00:00:03 2000
  run `hg cloud sl -w <workspace name>` to view the commits
  run `hg cloud switch -w <workspace name>` to switch to a different workspace

  $ hg cloud list --available --policy-label warm --checkout-unixname worker-a
  commitcloud: searching workspaces for the 'server' repo
  the following commitcloud workspaces are available:
          warm-free (version 3) (labels warm,ci)
              last checkout: host-a /tmp/warm-free/newest/.hg (2 recorded) @ Sat Jan  1 00:00:03 2000
  run `hg cloud sl -w <workspace name>` to view the commits
  run `hg cloud switch -w <workspace name>` to switch to a different workspace

  $ hg cloud list --available --policy-label warm --checkout-hostname host-missing
  commitcloud: searching workspaces for the 'server' repo
  no available workspaces found with the prefix user/test/

  $ hg cloud list --available --policy-label warm --checkout-locations > $TESTTMP/cloud-list-checkout-locations.out
  $ grep '^        warm-free' $TESTTMP/cloud-list-checkout-locations.out
          warm-free (version 3) (labels warm,ci)
  $ grep '^            last checkout: host-a /tmp/warm-free/newest/.hg (2 recorded) @ Sat Jan  1 00:00:03 2000' $TESTTMP/cloud-list-checkout-locations.out
              last checkout: host-a /tmp/warm-free/newest/.hg (2 recorded) @ Sat Jan  1 00:00:03 2000

  $ hg cloud list --execution-snapshot 1111111111111111111111111111111111111111111111111111111111111111
  commitcloud: searching workspaces for the 'server' repo
  the following commitcloud workspaces are available:
          warm-busy (version 4) (leased by agent/test/lease until Fri Jan  1 00:00:00 2100) (agent agent/busy) (labels warm)
  run `hg cloud sl -w <workspace name>` to view the commits
  run `hg cloud switch -w <workspace name>` to switch to a different workspace
