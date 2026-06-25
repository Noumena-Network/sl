#require no-eden

  $ configure dummyssh
  $ enable commitcloud

  $ cat >> shared.rc << EOF
  > [commitcloud]
  > servicetype = local
  > servicelocation = $TESTTMP
  > auth_help = visit https://localhost/oauth to generate a registration token
  > education_page = https://someurl.com/wiki/CommitCloud
  > EOF

  $ newserver server
  $ echo base > base
  $ hg commit -Aqm base
  $ cd ..

  $ hg clone ssh://user@dummy/server client -q
  $ cd client
  $ cat ../shared.rc >> .hg/hgrc
  $ hg cloud join | grep 'commits synchronized'
  commitcloud: commits synchronized

  $ hg cloud status | grep '^Workspace State: active$'
  Workspace State: active
  $ hg cloud status | grep '^Workspace Version: 1$'
  Workspace Version: 1
