#require no-eden

  $ configure dummyssh
  $ enable commitcloud

  $ cat >> shared.rc << EOF
  > [commitcloud]
  > servicetype = local
  > servicelocation = $TESTTMP
  > EOF

  $ newserver server
  $ echo base > base
  $ hg commit -Aqm base
  $ cd ..

  $ hg clone ssh://user@dummy/server client -q
  $ cd client
  $ cat ../shared.rc >> .hg/hgrc
  $ hg cloud join -q

No-op sync should refresh the recorded sync time
  $ hg debugcloudstatus > before
  $ sleep 1
  $ hg cloud sync -q
  $ hg debugcloudstatus > after
  $ python <<'EOF'
  > import json
  > before = json.load(open("before"))["last_sync_time"]
  > after = json.load(open("after"))["last_sync_time"]
  > print(after > before)
  > EOF
  True
