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

  $ cat > $TESTTMP/workspacesdata << 'EOF'
  > { "workspaces_data" : { "workspaces": [
  >   { "name": "user/test/default", "archived": false, "version": 1 },
  >   { "name": "user/test/warm-free", "archived": false, "version": 3, "policy_labels": ["warm"] }
  > ] } }
  > EOF

  $ cat > $TESTTMP/checkoutlocations << 'EOF'
  > {
  >   "hostname": "host-default",
  >   "commit": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  >   "checkout_path": "/tmp/default/.hg",
  >   "shared_path": "/tmp/default/.hg",
  >   "timestamp": 946684800,
  >   "unixname": "test"
  > }
  > EOF

  $ cat > $TESTTMP/checkoutlocationsusertestwarmfree << 'EOF'
  > [
  >   {
  >     "hostname": "host-b",
  >     "commit": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
  >     "checkout_path": "/tmp/warm-b/.hg",
  >     "shared_path": "/tmp/warm-b/.hg",
  >     "timestamp": 946684801,
  >     "unixname": "worker-b"
  >   },
  >   {
  >     "hostname": "host-a",
  >     "commit": "cccccccccccccccccccccccccccccccccccccccc",
  >     "checkout_path": "/tmp/warm-a/.hg",
  >     "shared_path": "/tmp/warm-a/.hg",
  >     "timestamp": 946684802,
  >     "unixname": "worker-a"
  >   }
  > ]
  > EOF

Default workspace checkout-location lookup uses the local service record
  $ hg cloud checkout-locations
  the repository is not connected to any workspace, assuming the 'default' workspace
  commitcloud: fetching checkout locations for the 'user/test/default' workspace for the 'server' repo
  Workspace Name: user/test/default
  Checkout Locations: 1
    Location 1:
      Hostname: host-default
      Commit: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
      Checkout Path: /tmp/default/.hg
      Shared Path: /tmp/default/.hg
      Unixname: test
      Timestamp: Sat Jan  1 00:00:00 2000

Named workspace checkout-location lookup returns the newest location first
  $ hg cloud checkout-locations -w warm-free
  commitcloud: fetching checkout locations for the 'user/test/warm-free' workspace for the 'server' repo
  Workspace Name: user/test/warm-free
  Checkout Locations: 2
    Location 1:
      Hostname: host-a
      Commit: cccccccccccccccccccccccccccccccccccccccc
      Checkout Path: /tmp/warm-a/.hg
      Shared Path: /tmp/warm-a/.hg
      Unixname: worker-a
      Timestamp: Sat Jan  1 00:00:02 2000
    Location 2:
      Hostname: host-b
      Commit: bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
      Checkout Path: /tmp/warm-b/.hg
      Shared Path: /tmp/warm-b/.hg
      Unixname: worker-b
      Timestamp: Sat Jan  1 00:00:01 2000

Unknown workspaces return an empty record set through the local test service
  $ hg cloud checkout-locations -w missing
  commitcloud: fetching checkout locations for the 'user/test/missing' workspace for the 'server' repo
  Workspace Name: user/test/missing
  no checkout locations recorded for workspace user/test/missing
