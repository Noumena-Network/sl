#require no-eden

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

  $ cd ..
  $ hg clone 'ssh://user@dummy/server' client -q
  $ cd client

  $ hg cloud join
  commitcloud: this repository is now connected to the 'user/test/default' workspace for the 'server' repo
  commitcloud: synchronizing 'server' with 'user/test/default'
  commitcloud: nothing to upload
  commitcloud: commits synchronized
  finished in * (glob)

  $ hg cloud claim --ttl-seconds 600
  abort: please provide the lease holder with --holder
  [255]

  $ hg cloud claim --holder agent/test/1 --ttl-seconds 0
  abort: error: argument 'ttl-seconds': must be greater than 0
  [255]

  $ hg cloud claim --holder agent/test/1 --ttl-seconds 600
  commitcloud: workspace user/test/default is now leased by agent/test/1 until * (glob)

  $ hg cloud list | grep 'leased by agent/test/1'
          default (connected) (version 1) (leased by agent/test/1 until *) (glob)

  $ hg cloud status | grep '^Lease:'
  Lease: agent/test/1 until * (glob)

  $ echo leased > leased.txt
  $ hg commit -Aqm leased
  $ hg cloud sync | grep 'commits synchronized'
  commitcloud: commits synchronized

  $ hg cloud renew --holder agent/test/1 --ttl-seconds 1200
  commitcloud: workspace user/test/default is now leased by agent/test/1 until * (glob)

  $ hg cloud claim --holder agent/test/2 --ttl-seconds 600
  abort: workspace user/test/default is leased by agent/test/1
  [255]

  $ hg cloud release --holder agent/test/2
  abort: workspace user/test/default is leased by agent/test/1
  [255]

  $ cd ..
  $ hg clone 'ssh://user@dummy/server' client2 -q
  $ cd client2
  $ hg cloud join | grep 'commits synchronized'
  commitcloud: commits synchronized

  $ echo blocked > blocked.txt
  $ hg commit -Aqm blocked
  $ hg cloud sync > sync.out 2>&1; code=$?; grep 'leased by agent/test/1' sync.out; echo $code
  abort: workspace user/test/default is leased by agent/test/1
  255

  $ cd ../client
  $ hg cloud release --holder agent/test/1
  commitcloud: workspace user/test/default lease released for agent/test/1

  $ cd ../client2
  $ hg cloud sync | grep 'commits synchronized'
  commitcloud: commits synchronized

  $ cd ../client
  $ hg cloud list | grep 'leased by' || true

  $ hg cloud status | grep '^Lease:' || true

  $ hg cloud allocate -w allocmeta --holder agent/test/controller --ttl-seconds 600 --agent-id controller/local --policy-label warm --policy-label ci
  commitcloud: allocating the 'user/test/allocmeta' workspace for the 'server' repo
  commitcloud: workspace user/test/allocmeta is ready for the 'server' repo
  Workspace Name: user/test/allocmeta
  Workspace State: active
  Workspace Version: 1
  Workspace Owner: test
  Workspace Created: * (glob)
  Lease Holder: agent/test/controller until * (glob)
  Workspace Agent: controller/local
  Workspace Policy Labels: warm,ci

  $ hg cloud list --all | grep 'allocmeta'
          allocmeta (version 1) (leased by agent/test/controller until *) (agent controller/local) (labels warm,ci) (glob)

  $ hg cloud set-policy -w allocmeta --policy-label gpu
  commitcloud: updating allocator policy labels for the 'user/test/allocmeta' workspace for the 'server' repo
  abort: workspace user/test/allocmeta is leased by agent/test/controller
  [255]

  $ hg cloud release -w allocmeta --holder agent/test/controller
  commitcloud: workspace user/test/allocmeta lease released for agent/test/controller

  $ hg cloud set-policy -w allocmeta --policy-label gpu --policy-label burst
  commitcloud: updating allocator policy labels for the 'user/test/allocmeta' workspace for the 'server' repo
  commitcloud: workspace user/test/allocmeta policy labels updated for the 'server' repo
  Workspace Name: user/test/allocmeta
  Workspace State: active
  Workspace Version: 2
  Workspace Owner: test
  Workspace Created: * (glob)
  Workspace Agent: controller/local
  Workspace Policy Labels: gpu,burst

  $ hg cloud list --all | grep 'allocmeta'
          allocmeta (version 2) (agent controller/local) (labels gpu,burst)

  $ hg cloud set-policy -w allocmeta --clear
  commitcloud: updating allocator policy labels for the 'user/test/allocmeta' workspace for the 'server' repo
  commitcloud: workspace user/test/allocmeta policy labels updated for the 'server' repo
  Workspace Name: user/test/allocmeta
  Workspace State: active
  Workspace Version: 3
  Workspace Owner: test
  Workspace Created: * (glob)
  Workspace Agent: controller/local

  $ hg cloud info -w allocmeta | grep '^Workspace Policy Labels:' || true
