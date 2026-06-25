#require no-eden

  $ setconfig infinitepush.branchpattern=re:scratch/.+

Eagerepo server isn't compatible with infinitepush (but is compatible with
scratch bookmark pushes over SLAPI).
  $ disable infinitepush

  $ showgraph() {
  >    hg log -G -T "{desc}: {phase} {bookmarks} {remotenames}" -r "all()"
  > }

  $ newserver server
  $ cd $TESTTMP/server
  $ echo base > base
  $ hg commit -Aqm base
  $ echo 1 > public1
  $ hg commit -Aqm public1
  $ hg bookmark master
  $ hg prev -q
  [d20a80] base
  $ echo 2 > public2
  $ hg commit -Aqm public2
  $ hg bookmark other

  $ cd $TESTTMP
  $ clone server client1
  $ cd client1
  $ hg up -q remote/master
  $ hg cloud sync -q
  $ showgraph
  @  public1: public  remote/master
  │
  o  base: public
  

  $ cd $TESTTMP
  $ clone server client2
  $ cd client2
  $ hg up -q remote/master
  $ hg cloud sync -q
  $ showgraph
  @  public1: public  remote/master
  │
  o  base: public
  

  $ cd $TESTTMP
  $ clone server client3
  $ cd client3
  $ hg up -q remote/master
  $ hg cloud sync -q
  $ showgraph
  @  public1: public  remote/master
  │
  o  base: public
  

  $ cd $TESTTMP
  $ clone server client4
  $ cd client4
  $ hg up -q remote/master
  $ hg cloud sync -q
  $ showgraph
  @  public1: public  remote/master
  │
  o  base: public
  

Pull the other bookmark so we have a subscription.
  $ cd $TESTTMP/client1
  $ hg pull -B other
  pulling from test:server
  searching for changes
  prefetching tree for 9da34b1aa207
  $ hg book --list-subs
     remote/master             9da34b1aa207
     remote/other              4c8ee072cf16
  $ hg up -q 'desc("base")'

Push to a new public branch
  $ echo 3 > public3
  $ hg commit -Aqm public3
  $ hg push --to created --create
  pushing rev ec1dff19c429 to destination test:server bookmark created
  searching for changes
  exporting bookmark created
  $ hg book --list-subs
     remote/master             9da34b1aa207
     remote/other              4c8ee072cf16
  $ showgraph
  @  public3: draft
  │
  │ o  public2: public  remote/other
  ├─╯
  │ o  public1: public  remote/master
  ├─╯
  o  base: public
  

BUG! public3 is draft and 'created' is not subscribed to

Workaround this bug by pulling created
  $ hg pull -B created
  pulling from test:server
  prefetching tree for 9da34b1aa207
  $ showgraph
  @  public3: public  remote/created
  │
  │ o  public2: public  remote/other
  ├─╯
  │ o  public1: public  remote/master
  ├─╯
  o  base: public
  

Create a draft commit and push it to a scratch branch
  $ echo 1 > draft1
  $ hg commit -Aqm draft1
  $ hg push --to scratch/draft1 --create
  pushing rev d860d2fc26c5 to destination eager:$TESTTMP/server bookmark scratch/draft1
  edenapi: queue 1 commit for upload
  edenapi: queue 0 files for upload
  edenapi: queue 1 tree for upload
  edenapi: uploaded 1 tree
  edenapi: uploaded 1 commit
  creating remote bookmark scratch/draft1
  $ hg cloud sync -q
  $ hg up 'desc("base")'
  0 files updated, 0 files merged, 2 files removed, 0 files unresolved
  $ showgraph
  o  draft1: draft  remote/scratch/draft1
  │
  o  public3: public  remote/created
  │
  │ o  public2: public  remote/other
  ├─╯
  │ o  public1: public  remote/master
  ├─╯
  @  base: public
  
  $ hg cloud sync -q

  $ cd $TESTTMP/client2
  $ hg cloud sync -q
  $ hg book --list-subs
     remote/created            ec1dff19c429
     remote/master             9da34b1aa207
     remote/other              4c8ee072cf16
     remote/scratch/draft1     d860d2fc26c5
  $ showgraph
  o  draft1: draft  remote/scratch/draft1
  │
  o  public3: public  remote/created
  │
  │ o  public2: public  remote/other
  ├─╯
  │ @  public1: public  remote/master
  ├─╯
  o  base: public
  

Pull in this repo
  $ hg pull
  pulling from test:server
  prefetching tree for 9da34b1aa207
  $ showgraph
  o  draft1: draft  remote/scratch/draft1
  │
  o  public3: public  remote/created
  │
  │ o  public2: public  remote/other
  ├─╯
  │ @  public1: public  remote/master
  ├─╯
  o  base: public
  
Sync in the third repo
  $ cd $TESTTMP/client3
  $ hg cloud sync -q
  $ hg book --list-subs
     remote/created            ec1dff19c429
     remote/master             9da34b1aa207
     remote/other              4c8ee072cf16
     remote/scratch/draft1     d860d2fc26c5
  $ showgraph
  o  draft1: draft  remote/scratch/draft1
  │
  o  public3: public  remote/created
  │
  │ o  public2: public  remote/other
  ├─╯
  │ @  public1: public  remote/master
  ├─╯
  o  base: public
  

Remove these remote bookmarks

  $ hg hide remote/scratch/draft1
  hiding commit d860d2fc26c5 "draft1"
  1 commit hidden
  unsubscribing remote bookmark "remote/scratch/draft1"
  1 remote bookmark unsubscribed
  hint[undo]: you can undo this using the `hg undo` command
  hint[hint-ack]: use 'hg hint --ack undo' to silence these hints
Remove the subscribed non-scratch remote bookmarks through the supported command path
  $ hg book -d remote/other remote/created
  $ showgraph
  @  public1: draft
  │
  o  base: draft
  $ hg cloud sync -q

Sync in the first repo, the bookmarks should be removed.
They were removed in the client3 ("remote/scratch/draft1" via `hg hide` and "remote/other", "remote/created" via `hg book -d`)
  $ cd $TESTTMP/client1
  $ hg book --list-subs
     remote/created            ec1dff19c429
     remote/master             9da34b1aa207
     remote/other              4c8ee072cf16
     remote/scratch/draft1     d860d2fc26c5
  $ hg cloud sync -q
  $ hg book --list-subs
     remote/master             9da34b1aa207
  $ showgraph
  o  public1: public  remote/master
  │
  @  base: public
  

Make an unrelated change to the cloud workspace and sync again
  $ hg book local
  $ hg cloud sync -q

Sync in the third repo again
  $ cd $TESTTMP/client3
  $ hg cloud sync -q
  $ hg book --list-subs
     remote/master             9da34b1aa207
  $ showgraph
  @  public1: public  remote/master
  │
  o  base: public local
  

Bookmark "remote/scratch/draft1" shoudn't come back after a pull
  $ hg pull
  pulling from test:server
  prefetching tree for 9da34b1aa207
  $ hg book --list-subs
     remote/master             9da34b1aa207
  $ showgraph
  @  public1: public  remote/master
  │
  o  base: public local
  

Sync in the fourth repo
  $ cd $TESTTMP/client4
  $ hg cloud sync
  commitcloud: synchronizing 'server' with 'user/test/default'
  commitcloud: nothing to upload
  commitcloud: commits synchronized
  finished in * sec (glob)

  $ hg book --list-subs
     remote/master             9da34b1aa207
  $ showgraph
  @  public1: public  remote/master
  │
  o  base: public local
  

Sync in the second repo with one of the deleted bookmarks protected
  $ cd $TESTTMP/client2
  $ setconfig remotenames.selectivepulldefault="master, other"
  $ hg cloud sync
  commitcloud: synchronizing 'server' with 'user/test/default'
  commitcloud: nothing to upload
  commitcloud: commits synchronized
  finished in 0.00 sec
  $ showgraph
  o  public2: public  remote/other
  │
  │ @  public1: public  remote/master
  ├─╯
  o  base: public local
  

The other bookmark is now revived in the other repos
  $ cd $TESTTMP/client4
  $ hg cloud sync -q
  $ showgraph
  o  public2: public  remote/other
  │
  │ @  public1: public  remote/master
  ├─╯
  o  base: public local
  
Regression: EdenAPI push draft selection must not use legacy pull for a
server-sourced remote bookmark value. External slapi+http destinations do not
support the legacy pull path used by non-EdenAPI push. The stub EdenAPI client
raises if any fetch is attempted: the bookmark node is already known locally,
so draft selection must complete without legacy pull or EdenAPI fetches.
  $ echo regression > edenapi-draft-selection
  $ hg commit -Aqm edenapi-draft-selection
  $ hg debugshell --command 'from sapling import push
  > class StubEdenApi:
  >     def commitgraph(self, nodes, common):
  >         raise AssertionError("commitgraph must not be called for locally known nodes")
  > curr = push.RemoteBookmarkValue(repo["remote/master"].node(), push.RemoteBookmarkValueSource.SERVER)
  > nodes = push.get_draft_nodes(repo, "slapi+http://example/repo", repo["."].node(), "master", curr, edenapi=StubEdenApi())
  > print([repo[n].description() for n in nodes])'
  ['edenapi-draft-selection']
