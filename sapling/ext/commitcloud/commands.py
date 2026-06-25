# Copyright (c) Meta Platforms, Inc. and affiliates.
#
# This software may be used and distributed according to the terms of the
# GNU General Public License version 2.


import errno
import socket
import subprocess
import time

from sapling import (
    bookmarks as bookmarksmod,
    cmdutil,
    edenapi_upload,
    error,
    hg,
    hintutil,
    lock as lockmod,
    node as nodemod,
    progress,
    registrar,
    scmutil,
    util,
    visibility,
)
from sapling.i18n import _

from . import (
    background,
    backuplock,
    backupstate,
    baseservice,
    error as ccerror,
    interactivehistory,
    megarepoimport,
    move,
    scmdaemon,
    service,
    subscription,
    sync,
    syncstate,
    upload,
    util as ccutil,
    workspace,
)

cmdtable = {}
command = registrar.command(cmdtable)

pullopts = [
    (
        "",
        "full",
        None,
        _("pull all workspace commits into the local repository, don't omit old ones."),
    )
]

createopts = [
    (
        "",
        "create",
        None,
        _(
            "create the workspace if it doesn't exist (applicable to all non default workspaces)"
        ),
    )
]

leaseholderopt = [
    ("", "holder", "", _("lease holder identifier (required)")),
]

leasettlopt = [
    ("", "ttl-seconds", "", _("lease duration in seconds (required)")),
]

agentidopt = [
    ("", "agent-id", "", _("allocator agent identifier")),
]

policylabelopt = [
    ("", "policy-label", [], _("allocator policy label (repeatable)"), _("LABEL")),
]

snapshottargetfilteropt = [
    ("", "snapshot-target", "", _("exact workspace snapshot target to match"), _("ID")),
]

materializedsnapshotfilteropt = [
    (
        "",
        "materialized-snapshot",
        "",
        _("exact last materialized snapshot to match"),
        _("ID"),
    ),
]

checkoutlocationsopt = [
    (
        "",
        "checkout-locations",
        None,
        _("show the latest known checkout location for each workspace"),
    ),
]

checkouthostnamefilteropt = [
    (
        "",
        "checkout-hostname",
        "",
        _("exact checkout-location hostname to match"),
        _("HOST"),
    ),
]

checkoutunixnamefilteropt = [
    (
        "",
        "checkout-unixname",
        "",
        _("exact checkout-location unixname to match"),
        _("UNIXNAME"),
    ),
]

executionsnapshotfilteropt = [
    (
        "",
        "execution-snapshot",
        "",
        _("exact last execution snapshot to match"),
        _("ID"),
    ),
]

executionkindfilteropt = [
    ("", "execution-kind", "", _("exact last execution kind to match"), _("KIND")),
]

executionstatusfilteropt = [
    (
        "",
        "execution-status",
        "",
        _("exact last execution status to match"),
        _("STATUS"),
    ),
]

executionkindopt = [
    ("", "kind", "", _("execution kind to record"), _("KIND")),
]

executionstatusopt = [
    ("", "status", "", _("execution status to record"), _("STATUS")),
]

clearexecutionopt = [
    ("", "clear", None, _("clear the recorded execution result")),
]

allocatefirstopt = [
    (
        "",
        "allocate",
        None,
        _("allocate or reserve the workspace before resolving and restoring a snapshot"),
    ),
]

clearpolicyopt = [
    ("", "clear", None, _("clear all allocator policy labels")),
]

clearsnapshottargetopt = [
    ("", "clear", None, _("clear the workspace snapshot target")),
]

availableonlyopt = [
    (
        "",
        "available",
        None,
        _("list only workspaces that are currently unarchived and not actively leased"),
    ),
]

# The option could be useful if the current workspace is broken in some way
switchopt = [
    (
        "",
        "force",
        None,
        _(
            "discard local changes, do not sync the current workspace when switch to another one (ADVANCED)"
        ),
    )
]


@command("cloud", [], "SUBCOMMAND ...")
def cloud(ui, repo, **opts):
    """backup your commits and synchronise them via Commit Cloud

    Commit Cloud is the modern infrastructure for backing up your draft commits and bookmarks.

    Commit Cloud introduces a new abstraction: the Commit Cloud workspace.
    A workspace holds a set of draft commits and bookmarks.
    You can think of it as a backup of the contents of your smartlog in the cloud.
    You can have multiple workspaces (and so multiple smartlogs) and switch between them.

    Commit Cloud lets you synchronize commits and bookmarks between
    different copies of the same repository if they are connected to the same Commit Cloud workspace.
    This may be useful, for example, to keep your laptop and desktop computers in sync.

    Use '@prog@ cloud join' to connect your repository to the default Commit Cloud workspace and get started.

    Use '@prog@ cloud sync' to trigger a new backup and synchronization. Backups and synchronizations
    also happen automatically in the background as you create and modify commits.

    Use '@prog@ cloud switch' to change which workspace you are connected to.
    Use '@prog@ cloud list' to see your workspaces.

    Use '@prog@ cloud leave' to stop using commit cloud workspaces.
    """
    raise error.Abort(
        "you need to specify a subcommand (run with --help to see a list of subcommands)"
    )


subcmd = cloud.subcommand(
    categories=[
        (
            "Connect to a Cloud workspace",
            ["authenticate", "join", "switch", "leave"],
        ),
        ("Synchronize with the connected Cloud workspace", ["sync"]),
        (
            "Manage Cloud workspaces",
            [
                "allocate",
                "delete",
                "undelete",
                "list",
                "rename",
                "reclaim",
                "set-policy",
                "materialize",
            ],
        ),
        ("Manage Cloud workspace leases", ["claim", "release"]),
        ("Inspect Cloud workspace state", ["status", "snapshots"]),
        ("View the smartlog for a Cloud workspace", ["sl", "ssl"]),
        ("View commits for a Cloud workspace", ["log"]),
        (
            "Back up commits",
            ["upload", "check"],
        ),
        ("Manage automatic backup or sync", ["disable", "enable"]),
        ("Enable sharing for a Cloud workspace", ["share"]),
        (
            "Manage commits and bookmarks in workspaces",
            ["move", "copy", "hide"],
        ),
        (
            "Import workspaces from different repositories (requires megarepo support)",
            ["import"],
        ),
    ]
)


@subcmd(
    "join|connect",
    [
        ("", "switch", None, _("switch to another workspace")),
        ("", "merge", None, _("merge to another workspace")),
    ]
    + createopts
    + workspace.workspaceopts
    + pullopts
    + switchopt,
)
def cloudjoin(ui, repo, **opts):
    """connect the local repository to a Commit Cloud workspace ('default' workspace with no arguments)

    Local commits and bookmarks will be backed up to the Commit Cloud and
    synchronized between all repositories that have been connected
    to the same Commit Cloud workspace

    Use `@prog@ cloud sync` to trigger a new backup and synchronization.
    """

    checkauthenticated(ui, repo)

    workspacename = workspace.parseworkspace(ui, opts)
    if workspacename is None:
        workspacename = workspace.defaultworkspace(ui)

    currentworkspace = workspace.currentworkspace(repo)

    switch = opts.get("switch")
    merge = opts.get("merge")
    create = opts.get("create")
    reponame = ccutil.getreponame(repo)
    serv = service.get(ui, repo) if (create or currentworkspace) else None

    if switch and merge:
        ui.status(
            _(
                "'switch' and 'merge' options can not be provided together, please choose one over another\n"
            ),
            component="commitcloud",
        )
        return 1

    if currentworkspace == workspacename:
        ui.status(
            _(
                "this repository has been already connected to the '%s' workspace for the '%s' repo\n"
            )
            % (workspacename, ccutil.getreponame(repo)),
            component="commitcloud",
        )
        return _cloudsync(ui, repo, **opts)

    # Check the current workspace and perform necessary clean up.
    # If the local repository is already connected to some workspace,
    # make sure that we perform correct merge or switch.
    # If the local repository is not connected yet to any workspace,
    # all local changes will be moved to the destination workspace (merge).
    if currentworkspace:
        if not switch and not merge:
            ui.status(
                _(
                    "this repository is already connected to the '%s' workspace, run `@prog@ cloud join --help`\n"
                )
                % currentworkspace,
                component="commitcloud",
            )
            return 1

        # check that the workspace exists if the destination workspace
        # doesn't equal to the default workspace for the current user
        if not create and workspace != workspace.defaultworkspace(ui):
            if not serv.getworkspace(reponame, workspacename):
                raise error.Abort(
                    _(
                        "this repository can not be switched to the '%s' workspace\n"
                        "the workspace doesn't exist (please use --create option to create the workspace)"
                    )
                    % workspacename
                )

        if switch:
            # sync all the current commits and bookmarks before switching workspace
            if not opts.get("force"):
                try:
                    _cloudsync(ui, repo, **opts)
                except ccerror.BadRequestError:
                    # the sync error can happen if the current workspace is missing on the server
                    # if it has been renamed or removed
                    if not serv.getworkspace(reponame, currentworkspace):
                        raise error.Abort(
                            _(
                                "the current workspace '%s' has been renamed or removed, please use '--force' option to skip the sync step\n"
                                "note: using --force will discard the local view of commits but you can add commits back with `@prog@ unhide`\n"
                            )
                            % currentworkspace
                        )
                    else:
                        raise
            ui.status(
                _(
                    "now this repository will be switched from the '%s' to the '%s' workspace\n"
                )
                % (currentworkspace, workspacename),
                component="commitcloud",
            )
            with (
                backuplock.lock(repo),
                repo.wlock(),
                repo.lock(),
                repo.transaction(
                    "Commit Cloud switch workspace clean up transaction"
                ) as tr,
            ):
                # check that the current location is a public commit
                if repo["."].mutable():
                    # * get the public root of the current commit
                    # * get the "main" bookmark that represents the main commit history
                    # * if the root is an ancestor of that bookmark, then update to it (the commit will be public in dst workspace)
                    currentnode = repo["."]
                    newnode = currentnode
                    while newnode.mutable():
                        newnode = newnode.p1()

                    publicroot = newnode
                    mainbookmark = bookmarksmod.mainbookmark(repo)
                    mainbookmarknode = repo[mainbookmark]
                    if repo.changelog.isancestor(
                        publicroot.node(), mainbookmarknode.node()
                    ):
                        # enforce the precondition that working directory must be clean
                        cmdutil.bailifchanged(repo)
                        hg.update(repo, newnode, False)
                        ui.status(
                            _("working directory now at %s\n")
                            % ui.label(str(publicroot), "node")
                        )
                    else:
                        raise error.Abort(
                            _(
                                "this repository can not be switched to the '%s' workspace\n"
                                "please update your location to a public commit first like `@prog@ up %s`"
                            )
                            % (workspacename, mainbookmark)
                        )
                # remove heads and bookmarks before connecting to a new workspace
                visibility.setvisibleheads(repo, [])
                # remove all local bookmarks
                bmremove = []
                for key in sync._getbookmarks(repo).keys():
                    bmremove.append((key, None))
                repo._bookmarks.applychanges(repo, tr, bmremove)
                # remove all remote bookmarks (if sync of them enabled)
                bmremove = {
                    key: nodemod.nullhex
                    for key in sync._getremotebookmarks(repo).keys()
                }
                sync._updateremotebookmarks(repo, tr, bmremove)
                # erase state if the repo has been connected before to the destination workspace
                syncstate.SyncState.erasestate(repo, workspacename)
                # erase the state of the current workspace too
                syncstate.SyncState.erasestate(repo, currentworkspace)
                # clear subscription
                subscription.remove(repo)
                # clear workspace
                workspace.clearworkspace(repo)

        if merge:
            ui.status(
                _(
                    "this repository will be reconnected from the '%s' to the '%s' workspace\n"
                )
                % (currentworkspace, workspacename),
                component="commitcloud",
            )
            ui.status(
                _(
                    "all local commits and bookmarks will be merged into '%s' workspace\n"
                )
                % workspacename,
                component="commitcloud",
            )
            # TODO: suggest user to archive the old workspace if they want to
            # clear subscription
            subscription.remove(repo)
            # clear workspace
            workspace.clearworkspace(repo)
    else:
        if switch and not sync._iscleanrepo(repo):
            ui.status(
                _(
                    "this repository can not be switched to the '%s' workspace\n"
                    "the repository is not connected to any workspace yet and contains local commits or bookmarks\n"
                )
                % workspacename,
                component="commitcloud",
            )
            return 1

    # connect to a new workspace
    if create:
        with progress.spinner(ui, _("creating workspace")):
            serv.createworkspace(reponame, workspacename)

    workspace.setworkspace(repo, workspacename)
    ui.status(
        _("this repository is now connected to the '%s' workspace for the '%s' repo\n")
        % (workspacename, reponame),
        component="commitcloud",
    )
    _cloudsync(ui, repo, **opts)


@subcmd(
    "switch",
    [] + createopts + workspace.workspaceopts + pullopts + switchopt,
)
def switchworkspace(ui, repo, **opts):
    """switch the local repository to a different Commit Cloud workspace"""
    opts.update({"switch": True})
    cloudjoin(ui, repo, **opts)


@subcmd("rejoin|reconnect", [] + workspace.workspaceopts + pullopts)
def cloudrejoin(ui, repo, **opts):
    """reconnect the local repository to Commit Cloud

    If the local repository is not connected to Commit Cloud, attempt to connect
    it.  If the repository cannot be connected, then display a message
    describing how to connect to Commit Cloud.

    If connection is successful, then commits and bookmarks will be synchronized
    between all repositories that have been connected to the same Commit Cloud workspace.

    Use `@prog@ cloud sync` to trigger a new synchronization.
    """
    if workspace.currentworkspace(repo):
        return

    active = []
    try:
        workspacename = workspace.parseworkspace(ui, opts)
        if workspacename is None:
            # If the workspace name is not given, figure out the sensible default.
            # The specific hostname workspace will be preferred over the default workspace.
            reponame = ccutil.getreponame(repo)
            hostnameworkspace = workspace.hostnameworkspace(ui)
            winfos = service.get(ui, repo).getworkspaces(
                reponame, workspace.userworkspaceprefix(ui)
            )

            active = [winfo for winfo in winfos if not winfo.archived]

            if winfos and any([winfo.name == hostnameworkspace for winfo in active]):
                workspacename = hostnameworkspace
            else:
                workspacename = workspace.defaultworkspace(ui)

        ui.status(
            _("attempting to connect to the '%s' workspace for the '%s' repo\n")
            % (workspacename, ccutil.getreponame(repo)),
            component="commitcloud",
        )

        # update the raw_workspace option as workspacename has been already parsed
        for opt in workspace.workspaceopts:
            opts.pop(opt[1], None)
        opts.update({"raw_workspace": workspacename})
        cloudjoin(ui, repo, **opts)

    except ccerror.RegistrationError:
        ui.status(
            _("unable to connect: not authenticated with Commit Cloud on this host\n"),
            component="commitcloud",
        )
        educationpage = ui.config("commitcloud", "education_page")
        if educationpage:
            ui.status(_("learn more about Commit Cloud at %s\n") % educationpage)

    else:
        # provide a hint if several alternatives have been available
        if len(active) > 1:
            hintutil.trigger("commitcloud-switch", ui, active)


@subcmd("leave|disconnect")
def cloudleave(ui, repo, **opts):
    """disconnect the local repository from Commit Cloud

    Commits and bookmarks will no longer be synchronized with your Commit Cloud Workspace.
    """
    oldworkspacename = workspace.currentworkspace(repo)

    if not oldworkspacename:
        ui.status(
            _("this repository is not connected to any Commit Cloud Workspace\n"),
            component="commitcloud",
        )
        return

    confirmed = True

    if ui.interactive():
        ui.status(
            _(
                "you are about to leave Commit Cloud Sync, our infrastructure for backing up your draft commits and bookmarks\n"
                "this will make it harder to recover your work if you need to restore your commits on a new machine\n"
            ),
            component="commitcloud",
        )
        supportcontact = ui.config("ui", "supportcontact")
        if supportcontact:
            ui.status(
                _(
                    "help us to make your experience better by sharing your feedback with %s\n"
                )
                % supportcontact,
                component="commitcloud",
            )
        educationpage = ui.config("commitcloud", "education_page")
        if educationpage:
            ui.status(
                _(
                    "learn more about Commit Cloud Sync and Commit Cloud Workspaces at %s\n"
                )
                % educationpage,
                component="commitcloud",
            )
        prompt = _(
            "are you sure you want to disconnect the repo '%s' from the '%s' workspace [yn]:\n"
        ) % (ccutil.getreponame(repo), oldworkspacename)
        ui.write(ui.label(prompt, "ui.prompt"))
        confirmed = ui.prompt("", default="").strip().lower().startswith("y")

    if not confirmed:
        return

    subscription.remove(repo)
    workspace.clearworkspace(repo)
    ui.status(
        _("this repository is now disconnected from the '%s' workspace\n")
        % oldworkspacename,
        component="commitcloud",
    )


cloudsmartlogopts = [
    (
        "d",
        "date",
        "",
        _(
            "show version of the smartlog on date specified (or on the first later date if there are no updates on the given date)"
        ),
        _("DATE"),
    ),
    (
        "",
        "workspace-version",
        "",
        "show the specified version of the smartlog",
        _("NUM"),
    ),
    (
        "H",
        "history",
        None,
        "show interactive view for historical versions of smartlog",
    ),
]


@subcmd(
    "log",
    [
        ("T", "template", "", _("display with template"), _("TEMPLATE")),
        ("l", "limit", "", _("limit number of changes displayed"), _("NUM")),
        ("d", "date", "", _("show revisions matching date spec"), _("DATE")),
    ]
    + workspace.workspaceopts,
)
def cloudlog(ui, repo, **opts):
    """print the content of a given Commit Cloud workspace.

    By default, '@prog@ cloud log' prints the commit's hash, non-trivial parents, user,
    date, time, and the single-line summary for all draft commits from the given workspace.
    When the "-v/--verbose" option is used, the full commit message is shown.

    The style can be customised via a template.

    The command allows the user to specify a date or date range,
    this date spec is for selecting certain time range for the latest version of the commit cloud smartlog.
    This feature is not related to Commit Cloud History.

    For example:
        @prog@ cloud log -d "may 2022 to jul 2022"
        @prog@ cloud log -d "2022-11-29"

    See '@prog@ help dates' to learn more about date formats and date ranges.
    """

    date = opts.get("date")
    if date:
        datematcher = util.matchdate(date)
    else:

        def datematcher(date):
            return True

    reponame = ccutil.getreponame(repo)
    workspacename = workspace.parseworkspaceordefault(ui, repo, opts)

    with progress.spinner(ui, _("fetching")):
        serv = service.get(ui, repo)
        slinfo = serv.getsmartlog(reponame, workspacename, repo, 0)

    # show all draft nodes using the provided or default template
    ui.pager("log")
    firstpublic, revdag = serv.makedagwalkerwithparents(slinfo, repo)
    displayer = cmdutil.show_changeset(ui, repo, opts, buffered=True)
    limit = cmdutil.loglimit(opts)

    for rev, _type, ctx, parents in revdag:
        if ctx.mutable() and datematcher(ctx.date()[0]):
            if limit is not None:
                if limit == 0:
                    break
                limit = limit - 1
            displayer.show(ctx)
            displayer.flush(ctx)
    displayer.close()


@subcmd(
    "smartlog|sl",
    [
        ("T", "template", "", _("display with template"), _("TEMPLATE")),
    ]
    + cloudsmartlogopts
    + workspace.workspaceopts,
)
def cloudsmartlog(ui, repo, templatealias="sl_cloud", **opts):
    """get smartlog view for the workspace specified

    If the requested template is not defined in the config
    the command provides a simple view as a list of draft commits.
    """

    reponame = ccutil.getreponame(repo)
    workspacename = workspace.parseworkspaceordefault(ui, repo, opts)

    if opts.get("history"):
        interactivehistory.showhistory(
            ui, repo, reponame, workspacename, templatealias, **opts
        )
        return

    date = opts.get("date")
    version = opts.get("workspace_version")
    if date:
        parseddate = util.parsedate(date)
    else:
        parseddate = None

    if version and date:
        raise error.Abort(
            "'--workspace-version' and '--date' options can't be both provided"
        )

    ui.status(
        _("searching draft commits for the '%s' workspace for the '%s' repo\n")
        % (workspacename, reponame),
        component="commitcloud",
    )
    serv = service.get(ui, repo)

    flags = []
    if ui.configbool("commitcloud", "sl_showremotebookmarks"):
        flags.append("ADD_REMOTE_BOOKMARKS")

    if ui.configbool("commitcloud", "sl_showallbookmarks"):
        flags.append("ADD_ALL_BOOKMARKS")

    if parseddate is None and not version:
        with progress.spinner(ui, _("fetching")):
            slinfo = serv.getsmartlog(reponame, workspacename, repo, 0, flags)
    else:
        with progress.spinner(ui, _("fetching")):
            slinfo = serv.getsmartlogbyversion(
                reponame, workspacename, repo, parseddate, version, 0, flags
            )
    if parseddate or version:
        formatteddate = time.strftime(
            "%Y-%m-%d %H:%M:%S", time.localtime(slinfo.timestamp)
        )
        ui.status(
            _("Smartlog version %d \nsynced at %s\n\n")
            % (slinfo.version, formatteddate)
        )
    else:
        ui.status(_("Smartlog:\n\n"))
    # set up pager
    ui.pager("smartlog")

    if not opts.get("template"):
        smartlogstyle = ui.config("templatealias", templatealias)
        # if style is defined in templatealias section of config apply that style
        if smartlogstyle:
            opts["template"] = "{%s}" % smartlogstyle
        else:
            ui.debug(
                _("style %s is not defined, skipping") % smartlogstyle,
                component="commitcloud",
            )

    # show all the nodes
    firstpublic, revdag = serv.makedagwalker(slinfo, repo)
    displayer = cmdutil.show_changeset(ui, repo, opts, buffered=True)
    cmdutil.displaygraph(ui, repo, revdag, displayer, reserved=firstpublic)


@subcmd("supersmartlog|ssl", cloudsmartlogopts + workspace.workspaceopts)
def cloudsupersmartlog(ui, repo, **opts):
    """get super smartlog view for the given workspace"""
    cloudsmartlog(ui, repo, "ssl_cloud", **opts)


@subcmd(
    "copy",
    move.srcdstworkspaceopts + move.moveopts + createopts,
)
def cloudcopy(ui, repo, *revs, **opts):
    """copy commits or bookmarks to another commit cloud workspace"""
    opts.update(
        {
            "keep": True,
        }
    )
    return cloudmove(ui, repo, *revs, **opts)


@subcmd(
    "move",
    move.srcdstworkspaceopts + move.moveopts + createopts,
)
def cloudmove(ui, repo, *revs, **opts):
    """move commits or bookmarks to another commit cloud workspace"""

    repo.ignoreautobackup = True

    destination = opts.get("destination")
    rawdestination = opts.get("raw_destination")

    if destination and rawdestination:
        raise error.Abort(
            "conflicting 'destination' and 'raw-destination' options provided"
        )

    if destination:
        if destination == ".":
            destinationworkspace = workspace.currentworkspace(repo)
        else:
            destinationworkspace = workspace.userworkspaceprefix(ui) + destination
    else:
        if rawdestination:
            destinationworkspace = rawdestination
        else:
            raise error.Abort("'destination' workspace must be provided")

    source = opts.get("source")
    rawsource = opts.get("raw_source")

    if source and rawsource:
        raise error.Abort("conflicting 'source' and 'raw-source' options provided")

    if source:
        if source == ".":
            sourceworkspace = workspace.currentworkspace(repo)
        else:
            sourceworkspace = workspace.userworkspaceprefix(ui) + source
    else:
        if rawsource:
            sourceworkspace = rawsource
        else:
            sourceworkspace = workspace.currentworkspace(repo)

    if not sourceworkspace:
        raise error.Abort(
            _(
                "the repo is not connected to any workspace and 'source' workspace is not specified"
            )
        )

    if sourceworkspace == destinationworkspace:
        raise error.Abort(
            _(
                "the source workspace '%s' and the destination workspace '%s' are the same"
            )
            % (sourceworkspace, destinationworkspace)
        )

    serv = service.get(ui, repo)
    reponame = ccutil.getreponame(repo)
    currentworkspace = workspace.currentworkspace(repo)

    # Validate source workspace
    if sourceworkspace != currentworkspace:
        if not serv.getworkspace(reponame, sourceworkspace):
            raise error.Abort(
                _(
                    "can't move anything from the '%s' workspace\n"
                    "the workspace doesn't exist"
                )
                % sourceworkspace
            )

    # Validate or create destination workspace
    if not serv.getworkspace(reponame, destinationworkspace):
        confirmed = opts.get("create")

        if ui.interactive() and not confirmed:
            prompt = _(
                "the destination workspace doesn't exists, would you like to create the '%s' workspace for the repo '%s'[yn]:\n"
            ) % (destinationworkspace, reponame)
            ui.write(ui.label(prompt, "ui.prompt"))
            confirmed = ui.prompt("", default="").strip().lower().startswith("y")

        if not confirmed:
            raise error.Abort(
                _(
                    "can't move anything to the '%s' workspace\n"
                    "the workspace doesn't exist"
                )
                % destinationworkspace
            )

        with progress.spinner(ui, _("creating destination workspace")):
            local = sync._getremotebookmarks(repo)
            protected = set(sync._getprotectedremotebookmarks(repo))
            addremotes = {
                name: node for name, node in local.items() if name in protected
            }
            synced, cloudrefs = serv.updatereferences(
                reponame,
                destinationworkspace,
                0,
                newremotebookmarks=addremotes,
                leaseholder=syncstate.SyncState(repo, destinationworkspace).leaseholder,
            )

    keep = opts.get("keep")

    operation = "copying" if keep else "moving"

    ui.status(
        _(
            "%s requested commits and bookmarks from '%s' to '%s' workspace for the '%s' repo\n"
        )
        % (operation, sourceworkspace, destinationworkspace, reponame),
        component="commitcloud",
    )

    revs = list(revs) + opts.get("rev", [])
    bookmarks = opts.get("bookmark", [])
    remotebookmarks = opts.get("remotebookmark", [])

    if move.moveorhide(
        repo,
        sourceworkspace,
        revs,
        bookmarks,
        remotebookmarks,
        destination=destinationworkspace,
        keep=keep,
    ):
        if (
            sourceworkspace == currentworkspace
            or destinationworkspace == currentworkspace
        ):
            return _cloudsync(ui, repo, **opts)


@subcmd(
    "hide",
    [] + move.moveopts + workspace.workspaceopts + cmdutil.dryrunopts,
)
def cloudhide(ui, repo, *revs, **opts):
    """remove commits or bookmarks from the cloud workspace"""

    repo.ignoreautobackup = True

    workspacename = workspace.parseworkspaceordefault(ui, repo, opts)

    revs = list(revs) + opts.get("rev", [])
    bookmarks = opts.get("bookmark", [])
    remotebookmarks = opts.get("remotebookmark", [])

    if move.moveorhide(
        repo,
        workspacename,
        revs,
        bookmarks,
        remotebookmarks,
        dry_run=opts.get("dry_run"),
    ):
        if workspacename == workspace.currentworkspace(repo):
            return _cloudsync(ui, repo, **opts)


def checkauthenticated(ui, repo):
    """check if authentication works by sending an empty request"""
    service.get(ui, repo).check()


@subcmd(
    "rollback",
    [
        ("", "to-version", "", _("version to rollback to")),
    ]
    + workspace.workspaceopts,
)
def cloudrollback(ui, repo, *revs, **opts):
    """rollback your commit cloud workspace to a specific version that you can get browsing `hg cloud sl --history`"""
    repo.ignoreautobackup = True

    workspacename = workspace.parseworkspace(ui, opts)
    if workspacename is None:
        workspacename = workspace.currentworkspace(repo)
    if workspacename is None:
        raise error.Abort(_("the repo is not connected to any workspace"))

    version = opts.get("to_version")
    if not version:
        raise error.Abort(_("workspace version must be specified"))

    version = int(version)
    serv = service.get(ui, repo)
    reponame = ccutil.getreponame(repo)

    ui.status(
        _("rollback workspace '%s' for the '%s' repo to match version %d\n")
        % (workspacename, reponame, version),
        component="commitcloud",
    )

    # cloud sync before and after rollback for the current workspace
    if workspacename == workspace.currentworkspace(repo):
        _cloudsync(ui, repo, **opts)
        serv.rollbackworkspace(reponame, workspacename, version)
        sync.refreshfromcloud(repo, full=opts.get("full"))
    else:
        serv.rollbackworkspace(reponame, workspacename, version)

    ui.status(
        _("rollback completed\n"),
        component="commitcloud",
    )


@subcmd(
    "listworkspaces|list",
    [
        (
            "",
            "user",
            "",
            _(
                "username, defaults to current user (specified by username or email address)"
            ),
        ),
        ("a", "all", None, _("list all workspaces, including archived")),
    ]
    + availableonlyopt
    + agentidopt
    + policylabelopt
    + checkoutlocationsopt
    + checkouthostnamefilteropt
    + checkoutunixnamefilteropt
    + snapshottargetfilteropt
    + materializedsnapshotfilteropt
    + executionsnapshotfilteropt
    + executionkindfilteropt
    + executionstatusfilteropt,
)
def cloudlistworkspaces(ui, repo, **opts):
    """list Commit Cloud workspaces that are available on the server for the user"""

    user = opts.get("user")
    workspacenameprefix = workspace.userworkspaceprefix(ui, user if user else None)
    currentworkspace = workspace.currentworkspace(repo)
    reponame = ccutil.getreponame(repo)
    activeonly = not opts.get("all")
    availableonly = bool(opts.get("available"))
    requestedagentid = opts.get("agent_id") or None
    requestedpolicylabels = tuple(opts.get("policy_label") or [])
    showcheckoutlocations = bool(opts.get("checkout_locations"))
    requestedcheckouthostname = (opts.get("checkout_hostname") or "").strip() or None
    requestedcheckoutunixname = (opts.get("checkout_unixname") or "").strip() or None
    requestedsnapshottarget = opts.get("snapshot_target") or None
    requestedmaterializedsnapshot = opts.get("materialized_snapshot") or None
    requestedexecutionsnapshot = opts.get("execution_snapshot") or None
    requestedexecutionkind = opts.get("execution_kind") or None
    requestedexecutionstatus = opts.get("execution_status") or None

    ui.status(
        _("searching workspaces for the '%s' repo\n") % reponame,
        component="commitcloud",
    )

    serv = service.get(ui, repo)
    winfos = serv.getworkspaces(
        reponame,
        workspacenameprefix,
        available_only=availableonly,
        agent_id=requestedagentid,
        policy_labels=requestedpolicylabels,
        snapshot_target=requestedsnapshottarget,
        materialized_snapshot=requestedmaterializedsnapshot,
        execution_snapshot=requestedexecutionsnapshot,
        execution_kind=requestedexecutionkind,
        execution_status=requestedexecutionstatus,
    )
    checkoutlocationsbyname = {}
    if showcheckoutlocations or requestedcheckouthostname or requestedcheckoutunixname:
        filteredwinfos = []
        for winfo in winfos:
            locations = _sortedcheckoutlocations(
                serv.getcheckoutlocations(reponame, winfo.name)
            )
            if requestedcheckouthostname:
                locations = [
                    location
                    for location in locations
                    if location.hostname == requestedcheckouthostname
                ]
            if requestedcheckoutunixname:
                locations = [
                    location
                    for location in locations
                    if location.unixname == requestedcheckoutunixname
                ]
            if (requestedcheckouthostname or requestedcheckoutunixname) and not locations:
                continue
            checkoutlocationsbyname[winfo.name] = locations
            filteredwinfos.append(winfo)
        if requestedcheckouthostname or requestedcheckoutunixname:
            winfos = filteredwinfos
    if not winfos:
        if availableonly:
            ui.write(
                _("no available workspaces found with the prefix %s\n")
                % workspacenameprefix
            )
        else:
            ui.write(_("no workspaces found with the prefix %s\n") % workspacenameprefix)
        return

    active, archived = [], []
    for winfo in winfos:
        (active if not winfo.archived else archived).append(winfo)

    if not active and activeonly:
        ui.write(
            _("no active workspaces found with the prefix %s\n") % workspacenameprefix
        )
        return

    ui.write(
        ui.label(_("the following commitcloud workspaces are available:\n"), "bold")
    )

    anyconnected = False
    now = int(time.time())
    for winfo in active if activeonly else active + archived:
        fullname, shortname = (winfo.name, winfo.name[len(workspacenameprefix) :])
        suffixes = []
        if fullname == currentworkspace:
            shortname = ui.label(shortname, "bold")
            anyconnected = True
            suffixes.append(_("connected"))
        if winfo.version is not None:
            suffixes.append(_("version %s") % winfo.version)
        leaseinfo = _activeleaseinfo(winfo, now)
        if leaseinfo:
            suffixes.append(leaseinfo)
        if getattr(winfo, "agent_id", None):
            suffixes.append(_("agent %s") % winfo.agent_id)
        policylabels = list(getattr(winfo, "policy_labels", ()) or [])
        if policylabels:
            suffixes.append(_("labels %s") % ",".join(policylabels))
        if winfo.archived:
            suffixes.append(_("archived"))

        suffix = "".join(_(" (%s)") % item for item in suffixes)
        ui.write(_("        %s%s\n") % (shortname, suffix))
        if showcheckoutlocations or requestedcheckouthostname or requestedcheckoutunixname:
            locations = checkoutlocationsbyname.get(fullname, [])
            if locations:
                latestlocation = locations[0]
                extrainfo = (
                    _(" (%d recorded)") % len(locations) if len(locations) > 1 else ""
                )
                latesttimestamp = (
                    time.ctime(int(latestlocation.timestamp))
                    if latestlocation.timestamp is not None
                    else _("unknown time")
                )
                ui.write(
                    _(
                        "            last checkout: %s %s%s @ %s\n"
                    )
                    % (
                        latestlocation.hostname,
                        latestlocation.checkout_path,
                        extrainfo,
                        latesttimestamp,
                    )
                )
            else:
                ui.write(_("            last checkout: none\n"))

    currentmayberenamed = (
        not user
        and not anyconnected
        and currentworkspace
        and currentworkspace.startswith(workspacenameprefix)
    )
    # current workspace is missing on the server
    if currentmayberenamed:
        ui.write(
            _("        %s (connected) (renamed or removed)\n")
            % ui.label(currentworkspace[len(workspacenameprefix) :], "bold")
        )

    ui.status(_("run `@prog@ cloud sl -w <workspace name>` to view the commits\n"))

    ui.status(
        _(
            "run `@prog@ cloud switch -w <workspace name>` to switch to a different workspace\n"
        )
    )

    if activeonly and archived:
        ui.status(
            _(
                "run `@prog@ cloud list --all` to list all workspaces, including deleted\n"
            )
        )


@subcmd(
    "listotherrepo",
    [
        (
            "",
            "raw-workspace",
            "",
            _("raw workspace name (e.g. '<prefix>/<username>/<workspace>')"),
        ),
        ("a", "all", None, _("list all workspaces, including archived")),
    ],
)
def cloudlistotherrepoworkspaces(ui, repo, **opts):
    """list Commit Cloud workspaces that have the same name across repos"""

    activeonly = not opts.get("all")
    workspacename = opts.get("raw_workspace")
    ui.status(
        _("searching workspaces with name '%s'\n") % workspacename,
        component="commitcloud",
    )

    serv = service.get(ui, repo)

    winfos = serv.getotherrepoworkspaces(workspacename)

    if not winfos:
        ui.write(_("no workspaces found with the name %s\n") % workspacename)
        return

    active, archived = [], []
    for winfo in winfos:
        (active if not winfo.archived else archived).append(winfo)

    if not active and activeonly:
        ui.write(_("no active workspaces found with the name %s\n") % workspacename)
        return

    ui.write(
        ui.label(
            _("the commitcloud workspace %s is available on the following repos:\n")
            % workspacename,
            "bold",
        )
    )

    for winfo in active if activeonly else active + archived:
        reponame = winfo.reponame
        if not winfo.archived:
            ui.write(_("        %s\n") % (reponame))
        else:
            ui.write(_("        %s (archived)\n") % (reponame))


def _updatesyncstateworkspaceinfo(repo, workspacename, workspaceinfo, leaseholder):
    version = getattr(workspaceinfo, "version", None)
    if version is None:
        return
    with repo.lock(), repo.transaction("cloudstate workspace") as tr:
        state = syncstate.SyncState(repo, workspacename)
        state.update(tr, newversion=version, newleaseholder=leaseholder)


def _writeworkspaceinfosummary(ui, winfo):
    ui.write(_("Workspace Name: %s\n") % winfo.name)
    ui.write(_("Workspace State: %s\n") % (_("archived") if winfo.archived else _("active")))
    ui.write(_("Workspace Version: %s\n") % winfo.version)
    if winfo.owner:
        ui.write(_("Workspace Owner: %s\n") % winfo.owner)
    if winfo.created_at is not None:
        ui.write(_("Workspace Created: %s\n") % time.ctime(int(winfo.created_at)))
    if winfo.lease_holder:
        leaseline = _("Lease Holder: %s") % winfo.lease_holder
        if winfo.lease_expires_at is not None:
            leaseline += _(" until %s") % _formatleaseexpiry(winfo.lease_expires_at)
        ui.write(leaseline + "\n")
    if getattr(winfo, "agent_id", None):
        ui.write(_("Workspace Agent: %s\n") % winfo.agent_id)
    policylabels = list(getattr(winfo, "policy_labels", ()) or [])
    if policylabels:
        ui.write(_("Workspace Policy Labels: %s\n") % ",".join(policylabels))
    if getattr(winfo, "snapshot_target", None):
        ui.write(_("Workspace Snapshot Target: %s\n") % winfo.snapshot_target)
    if getattr(winfo, "last_materialized_snapshot", None):
        ui.write(
            _("Last Materialized Snapshot: %s\n") % winfo.last_materialized_snapshot
        )
    if getattr(winfo, "last_materialized_at", None) is not None:
        ui.write(
            _("Last Materialized At: %s\n")
            % time.ctime(int(winfo.last_materialized_at))
        )
    if getattr(winfo, "last_materialized_by", None):
        ui.write(_("Last Materialized By: %s\n") % winfo.last_materialized_by)
    if getattr(winfo, "last_materialized_checkout_hostname", None):
        ui.write(
            _("Last Materialized Checkout Hostname: %s\n")
            % winfo.last_materialized_checkout_hostname
        )
    if getattr(winfo, "last_materialized_checkout_unixname", None):
        ui.write(
            _("Last Materialized Checkout Unixname: %s\n")
            % winfo.last_materialized_checkout_unixname
        )
    if getattr(winfo, "last_execution_snapshot", None):
        ui.write(_("Last Execution Snapshot: %s\n") % winfo.last_execution_snapshot)
    if getattr(winfo, "last_execution_kind", None):
        ui.write(_("Last Execution Kind: %s\n") % winfo.last_execution_kind)
    if getattr(winfo, "last_execution_status", None):
        ui.write(_("Last Execution Status: %s\n") % winfo.last_execution_status)
    if getattr(winfo, "last_execution_at", None) is not None:
        ui.write(_("Last Execution At: %s\n") % time.ctime(int(winfo.last_execution_at)))
    if getattr(winfo, "last_execution_by", None):
        ui.write(_("Last Execution By: %s\n") % winfo.last_execution_by)


def _writecheckoutlocationsummary(ui, workspacename, locations):
    if not locations:
        ui.write(_("no checkout locations recorded for workspace %s\n") % workspacename)
        return

    ui.write(_("Checkout Locations: %d\n") % len(locations))
    sortedlocations = _sortedcheckoutlocations(locations)
    for index, location in enumerate(sortedlocations, 1):
        ui.write(_("  Location %d:\n") % index)
        ui.write(_("    Hostname: %s\n") % location.hostname)
        ui.write(_("    Commit: %s\n") % location.commit)
        ui.write(_("    Checkout Path: %s\n") % location.checkout_path)
        ui.write(_("    Shared Path: %s\n") % location.shared_path)
        ui.write(_("    Unixname: %s\n") % location.unixname)
        if location.timestamp is not None:
            ui.write(_("    Timestamp: %s\n") % time.ctime(int(location.timestamp)))


def _sortedcheckoutlocations(locations):
    return sorted(
        locations,
        key=lambda location: (
            -(int(location.timestamp) if location.timestamp is not None else -1),
            location.hostname,
            location.checkout_path,
        ),
    )


@subcmd("workspaceinfo|info", [] + workspace.workspaceopts)
def cloudworkspaceinfo(ui, repo, **opts):
    """show Commit Cloud metadata for a single workspace"""

    checkauthenticated(ui, repo)

    workspacename = workspace.parseworkspaceordefault(ui, repo, opts)
    reponame = ccutil.getreponame(repo)
    ui.status(
        _("fetching workspace info for the '%s' workspace for the '%s' repo\n")
        % (workspacename, reponame),
        component="commitcloud",
    )
    winfo = service.get(ui, repo).getworkspace(reponame, workspacename)
    if winfo is None:
        raise error.Abort(_("unknown workspace: %s") % workspacename)
    _writeworkspaceinfosummary(ui, winfo)


@subcmd("checkout-locations|checkoutlocations", [] + workspace.workspaceopts)
def cloudcheckoutlocations(ui, repo, **opts):
    """show recorded checkout locations for a single workspace"""

    checkauthenticated(ui, repo)

    workspacename = workspace.parseworkspaceordefault(ui, repo, opts)
    reponame = ccutil.getreponame(repo)
    ui.status(
        _("fetching checkout locations for the '%s' workspace for the '%s' repo\n")
        % (workspacename, reponame),
        component="commitcloud",
    )
    locations = service.get(ui, repo).getcheckoutlocations(reponame, workspacename)
    ui.write(_("Workspace Name: %s\n") % workspacename)
    _writecheckoutlocationsummary(ui, workspacename, locations)


@subcmd(
    "allocateworkspace|allocate",
    []
    + workspace.workspaceopts
    + leaseholderopt
    + leasettlopt
    + agentidopt
    + policylabelopt,
)
def cloudallocateworkspace(ui, repo, **opts):
    """allocate a Commit Cloud workspace without reconnecting the local repository"""

    checkauthenticated(ui, repo)

    workspacename = workspace.parseworkspace(ui, opts)
    if workspacename is None:
        workspacename = workspace.defaultworkspace(ui)

    reponame = ccutil.getreponame(repo)
    lease_holder = opts.get("holder") or None
    ttl_seconds = opts.get("ttl_seconds") or None
    agent_id = opts.get("agent_id") or None
    policy_labels = tuple(opts.get("policy_label") or [])
    if bool(lease_holder) != bool(ttl_seconds):
        raise error.Abort(
            _("allocate lease requires both --holder and --ttl-seconds")
        )
    if (agent_id or policy_labels) and not (lease_holder and ttl_seconds):
        raise error.Abort(
            _("allocation metadata requires both --holder and --ttl-seconds")
        )
    ui.status(
        _("allocating the '%s' workspace for the '%s' repo\n")
        % (workspacename, reponame),
        component="commitcloud",
    )
    winfo = service.get(ui, repo).allocateworkspace(
        reponame,
        workspacename,
        lease_holder=lease_holder,
        ttl_seconds=ttl_seconds,
        agent_id=agent_id,
        policy_labels=policy_labels,
    )
    _updatesyncstateworkspaceinfo(repo, workspacename, winfo, lease_holder)
    ui.status(
        _("workspace %s is ready for the '%s' repo\n") % (winfo.name, reponame),
        component="commitcloud",
    )
    _writeworkspaceinfosummary(ui, winfo)


@subcmd(
    "set-policy|policy",
    [] + workspace.workspaceopts + policylabelopt + clearpolicyopt,
)
def cloudupdateworkspacepolicy(ui, repo, **opts):
    """update allocator policy labels for a Commit Cloud workspace"""

    checkauthenticated(ui, repo)

    workspacename = workspace.parseworkspaceordefault(ui, repo, opts)
    reponame = ccutil.getreponame(repo)
    clear = bool(opts.get("clear"))
    policy_labels = tuple(opts.get("policy_label") or [])
    if clear and policy_labels:
        raise error.Abort(_("cannot combine --clear with --policy-label"))
    if not clear and not policy_labels:
        raise error.Abort(_("specify at least one --policy-label or --clear"))

    ui.status(
        _("updating allocator policy labels for the '%s' workspace for the '%s' repo\n")
        % (workspacename, reponame),
        component="commitcloud",
    )
    winfo = service.get(ui, repo).updateworkspacepolicy(
        reponame,
        workspacename,
        () if clear else policy_labels,
    )
    ui.status(
        _("workspace %s policy labels updated for the '%s' repo\n")
        % (winfo.name, reponame),
        component="commitcloud",
    )
    _writeworkspaceinfosummary(ui, winfo)


@subcmd(
    "set-snapshot|snapshot-target",
    [] + workspace.workspaceopts + clearsnapshottargetopt,
    _("ID"),
)
def cloudupdateworkspacesnapshot(ui, repo, *snapshotids, **opts):
    """update the default snapshot target for a Commit Cloud workspace"""

    checkauthenticated(ui, repo)

    workspacename = workspace.parseworkspaceordefault(ui, repo, opts)
    reponame = ccutil.getreponame(repo)
    clear = bool(opts.get("clear"))
    if clear and snapshotids:
        raise error.Abort(_("cannot combine --clear with a snapshot id"))
    if clear:
        snapshotid = None
    else:
        _workspaceinfo, snapshotid = _resolveworkspacesnapshotid(
            ui,
            repo,
            reponame,
            workspacename,
            snapshotids,
            prefer_snapshottarget=False,
        )

    ui.status(
        _("updating the snapshot target for the '%s' workspace for the '%s' repo\n")
        % (workspacename, reponame),
        component="commitcloud",
    )
    winfo = service.get(ui, repo).updateworkspacesnapshot(
        reponame,
        workspacename,
        snapshotid,
    )
    ui.status(
        _("workspace %s snapshot target updated for the '%s' repo\n")
        % (winfo.name, reponame),
        component="commitcloud",
    )
    _writeworkspaceinfosummary(ui, winfo)


@subcmd("deleteworkspace|delete", [] + workspace.workspaceopts)
def clouddeleteworkspace(ui, repo, **opts):
    """delete (archive) workspace from commit cloud"""

    workspacename = workspace.parseworkspace(ui, opts)
    if workspacename is None:
        raise error.Abort(_("workspace name should be provided\n"))

    confirmed = True
    if ui.interactive():
        prompt = (
            _("are you sure you want to delete the workspace %s [yn]:\n")
            % workspacename
        )
        ui.write(ui.label(prompt, "ui.prompt"))
        confirmed = ui.prompt("", default="").strip().lower().startswith("y")

    if not confirmed:
        return

    reponame = ccutil.getreponame(repo)
    service.get(ui, repo).updateworkspacearchive(reponame, workspacename, True)
    ui.status(
        _("workspace %s has been deleted\n") % workspacename, component="commitcloud"
    )


@subcmd("undeleteworkspace|undelete", [] + workspace.workspaceopts)
def cloudundeleteworkspace(ui, repo, **opts):
    """restore (unarchive) workspace in commit cloud"""

    workspacename = workspace.parseworkspace(ui, opts)
    if workspacename is None:
        raise error.Abort(_("workspace name should be provided\n"))

    reponame = ccutil.getreponame(repo)
    service.get(ui, repo).updateworkspacearchive(reponame, workspacename, False)
    ui.status(
        _("workspace %s has been restored\n") % workspacename, component="commitcloud"
    )


@subcmd(
    "renameworkspace|rename",
    [
        (
            "s",
            "source",
            "",
            _("short name for the source workspace, defaults to the current workspace"),
        ),
        ("d", "destination", "", _("short name for the destination workspace")),
        ("", "rehost", None, _("rebind commit cloud workspace to the current host")),
        (
            "",
            "raw-source-workspace",
            "",
            _(
                "raw source workspace name (e.g. 'user/<username>/<workspace>'), "
                "permissions are checked on the server (ADVANCED)"
            ),
        ),
        (
            "",
            "raw-destination-workspace",
            "",
            _(
                "raw destination workspace name (e.g. 'user/<username>/<workspace>'), "
                "permissions are checked on the server (ADVANCED)"
            ),
        ),
    ],
)
def cloudrenameworkspace(ui, repo, skipconfirmation=False, **opts):
    """rename Commit Cloud workspace

    The command only supports renaming the workspaces of the current user.
    """

    source = opts.get("source")
    destination = opts.get("destination")
    rehost = opts.get("rehost")
    rawsource = opts.get("raw_source_workspace")
    rawdestination = opts.get("raw_destination_workspace")

    userworkspaceprefix = workspace.userworkspaceprefix(ui)
    (currentworkspace, locallyowned) = workspace.currentworkspacewithlocallyownedinfo(
        repo
    )
    reponame = ccutil.getreponame(repo)

    if destination and rehost:
        raise error.Abort(
            _("'rehost' option and 'destination' option are incompatible")
        )

    if not destination:
        destination = workspace.hostnameworkspace(ui) if rehost else rawdestination
        if not destination:
            raise error.Abort(_("please provide the destination workspace"))
    else:
        destination = userworkspaceprefix + destination

    if not source:
        if rawsource:
            source = rawsource
        # default to the current workspace
        elif currentworkspace:
            source = currentworkspace
            if not locallyowned:
                raise error.Abort(_("rename is only supported for personal workspaces"))
        else:
            raise error.Abort(
                _(
                    "the repo is not connected to any workspace, "
                    "please provide the source workspace"
                )
            )
    else:
        source = userworkspaceprefix + source

    if source == workspace.defaultworkspace(ui):
        raise error.Abort(_("rename of the default workspace is not allowed"))

    confirmed = True
    if ui.interactive() and not skipconfirmation:
        prompt = _(
            "are you sure you would like to rename the '%s' workspace to '%s' for the repo '%s'[yn]:\n"
        ) % (source, destination, reponame)
        ui.write(ui.label(prompt, "ui.prompt"))
        confirmed = ui.prompt("", default="").strip().lower().startswith("y")
    if not confirmed:
        return

    if source == currentworkspace:
        # sync all the current commits and bookmarks before rename
        _cloudsync(ui, repo, **opts)

    ui.status(
        _("rename the '%s' workspace to '%s' for the repo '%s'\n")
        % (source, destination, reponame),
        component="commitcloud",
    )

    service.get(ui, repo).renameworkspace(reponame, source, destination)

    if source == currentworkspace:
        with backuplock.lock(repo), repo.wlock(), repo.lock():
            # move the current state
            syncstate.SyncState.movestate(repo, source, destination)
            # move the subscription
            subscription.move(repo, source, destination)
            # update the current workspace name
            workspace.setworkspace(repo, destination)

    ui.status(_("rename successful\n"), component="commitcloud")


@subcmd(
    "reclaimworkspaces|reclaim",
    [
        (
            "",
            "user",
            "",
            _(
                "former username (can be specified by username or email address), "
                "defaults to the owner of the workspace the repo is connected to"
            ),
        )
    ],
)
def cloudreclaimworkspaces(ui, repo, **opts):
    """reclaim Commit Cloud workspaces to the current user

    The command is useful for username changes in configuration
    """
    reponame = ccutil.getreponame(repo)

    user = opts.get("user")
    if user:
        formeruserprefix = workspace.userworkspaceprefix(ui, user)
    else:
        (
            currentworkspace,
            migrationcheck,
        ) = workspace.currentworkspacewithusernamecheck(repo)

        if not migrationcheck:
            raise error.Abort(
                _(
                    "please, provide '--user' option, "
                    "can not identify the former username from the current workspace"
                )
            )
        formeruserprefix = currentworkspace.rpartition("/")[0] + "/"

    currentuserprefix = workspace.userworkspaceprefix(ui)

    if currentuserprefix == formeruserprefix:
        ui.status(
            _("nothing to reclaim: triggered for the same username\n"),
            component="commitcloud",
        )
        return 1

    formerworkspaces = list(
        service.get(ui, repo).getworkspaces(reponame, formeruserprefix)
    )

    if not formerworkspaces:
        ui.status(_("nothing to reclaim\n"), component="commitcloud")

    active, archived = [], []
    for winfo in formerworkspaces:
        (active if not winfo.archived else archived).append(winfo)

    def getshortname(formerworkspacename):
        return formerworkspacename[len(formeruserprefix) :]

    def reclaimhelper(workspaces, archived=False):
        if not workspaces:
            return

        archivedlabel = (
            ui.label(_("archived"), "bold")
            if archived
            else ui.label(_("active"), "bold")
        )
        ui.status(
            _("the following %s workspaces are reclaim candidates:\n") % archivedlabel,
            component="commitcloud",
        )
        for winfo in workspaces:
            ui.write(_("    %s\n") % getshortname(winfo.name))

        confirmed = True
        if ui.interactive():
            prompt = _(
                "are you sure you would like to reclaim the workspaces above [yn]:\n"
            )
            ui.write(ui.label(prompt, "ui.prompt"))
            confirmed = ui.prompt("", default="").strip().lower().startswith("y")

        if not confirmed:
            return

        for winfo in workspaces:
            shortname = getshortname(winfo.name)
            renameopts = {
                "raw_source_workspace": winfo.name,
                "raw_destination_workspace": currentuserprefix + shortname,
            }
            configoverride = {("ui", "quiet"): True}
            try:
                with ui.configoverride(configoverride):
                    cloudrenameworkspace(ui, repo, skipconfirmation=True, **renameopts)
            except Exception as e:
                ui.status(
                    ui.label(_("skipping the workspace '%s'\n") % shortname, "bold"),
                    component="commitcloud",
                )
                ui.status(_("reason: %s\n") % e)

        ui.status(
            _("reclaim of %s workspaces completed\n") % archivedlabel,
            component="commitcloud",
        )

    reclaimhelper(active)
    reclaimhelper(archived, archived=True)


@subcmd(
    "sync",
    scmdaemon.scmdaemonsyncopts
    + pullopts
    + [
        (
            "",
            "best-effort",
            False,
            _(
                "avoids taking the repo lock when possible, but may fail if "
                "other commands are running (ADVANCED)"
            ),
        ),
    ],
)
def cloudsync(ui, repo, **opts):
    """backup and synchronize commits with the commit cloud service"""
    return _cloudsync(ui, repo, **opts)


def _cloudsync(ui, repo, cloudrefs=None, **opts):
    repo.ignoreautobackup = True
    full = opts.get("full")
    besteffort = opts.get("best_effort")

    if scmdaemon.checkmaybeskiprun(repo, opts):
        return 0

    maybeversion = scmdaemon.parsemaybeworkspaceversion(opts)
    maybeworkspace = scmdaemon.parsemaybeworkspacename(opts)
    maybebgssh = scmdaemon.parsemaybebgssh(ui, opts)

    if maybebgssh:
        ui.setconfig("ui", "ssh", maybebgssh)

    reason = opts.get("reason")
    if reason:
        ui.log("commitcloud_sync_reason", commitcloud_sync_reason=reason)
    elif ui.interactive():
        ui.log("commitcloud_sync_reason", commitcloud_sync_reason="manual run")

    ret = sync.sync(
        repo,
        cloudrefs,
        full,
        maybeversion,
        maybeworkspace,
        connect_opts=opts,
        besteffort=besteffort,
    )
    return ret


@subcmd("recover", [] + pullopts)
def cloudrecover(ui, repo, **opts):
    """perform recovery for commit cloud

    Clear the local cache of commit cloud service state, and resynchronize
    the repository from scratch.
    """
    ui.status(_("clearing local commit cloud cache\n"), component="commitcloud")
    workspacename = workspace.currentworkspace(repo)
    if workspacename is None:
        raise ccerror.WorkspaceError(ui, _("undefined workspace"))
    syncstate.SyncState.erasestate(repo, workspacename)
    _cloudsync(ui, repo, **opts)


@subcmd(
    "check|isbackedup",
    [
        ("r", "rev", [], _("show the specified revision or revset"), _("REV")),
        ("", "remote", None, _("check on the remote server")),
        ("", "json", None, _("output in json format instead of human-readable")),
    ],
)
def cloudcheck(ui, repo, **opts):
    """check if commits have been backed up

    If no revision are specified then it checks working copy parent.
    """

    remote = opts.get("remote")
    jsondisplayer = opts.get("json")
    revs = opts.get("rev")

    if not revs:
        revs = ["."]

    unfi = repo
    revs = scmutil.revrange(repo, revs)
    helperkey = "results"

    if remote:
        # eden api based lookup
        nodestocheck = [repo[r].node() for r in revs]
        missingnodes = set(edenapi_upload._filtercommits(repo, nodestocheck))
        results = {
            helperkey: {nodemod.hex(n): n not in missingnodes for n in nodestocheck}
        }
    else:
        nodestocheck = [repo[r].hex() for r in revs]
        # local backup state based lookup
        backeduprevs = unfi.revs("backedup()")
        isbackedup = {
            node: (unfi[node].rev() in backeduprevs) or not unfi[node].mutable()
            for node in nodestocheck
        }

        results = {helperkey: isbackedup}

    if jsondisplayer:
        text = cmdutil.rendertemplate(ui, "{%s|json}" % helperkey, results)
        ui.write(text)
        return

    for n, result in results[helperkey].items():
        ui.write(n, " ")
        ui.write(_("backed up") if result else _("not backed up"))
        ui.write(_("\n"))


@subcmd("enable")
def cloudenable(ui, repo, **opts):
    """enable automatic backup or sync

    Enables backup or sync that has previously been disabled by ``@prog@ cloud disable``.
    """

    if background.autobackupenabled(repo):
        ui.write(_("background backup is already enabled\n"))
        return 0

    background.disableautobackup(repo, None)

    if background.autobackupenabled(repo):
        ui.write(_("background backup is enabled\n"))
    else:
        ui.write(_("background backup is disabled by configuration\n"))
    return 0


@subcmd("disable", [("", "hours", "1", "duration to disable backup or sync for")])
def backupdisable(ui, repo, **opts):
    """temporarily disable automatic backup or sync

    Disables automatic background backup or sync for the specified duration.
    """

    if not background.autobackupenabled(repo):
        ui.write(_("background backup was already disabled\n"), notice=_("note"))

    try:
        duration = int(opts.get("hours", 1)) * 60 * 60
    except ValueError:
        raise error.Abort(
            _(
                "error: argument 'hours': invalid int value: '{value}'\n".format(
                    value=opts.get("hours")
                )
            )
        )

    timestamp = int(time.time()) + duration
    background.disableautobackup(repo, timestamp)
    ui.write(
        _("background backup is now disabled until %s\n")
        % util.datestr(util.makedate(timestamp)),
        component="commitcloud",
    )

    try:
        with backuplock.trylock(repo):
            pass
    except error.LockHeld as e:
        if e.lockinfo.isrunning():
            ui.warn(
                _(
                    "'@prog@ cloud disable' does not affect running backup processes\n"
                    "(kill the background process - pid %s on %s - gracefully if needed)\n"
                )
                % (e.lockinfo.uniqueid, e.lockinfo.namespace),
                notice=_("warning"),
            )
    return 0


@subcmd("share")
def shareworkspace(ui, repo, **opts):
    """marks the given workspace for sharing and prints out the corresponding ACL"""
    workspacename = workspace.currentworkspace(repo)
    if workspacename is None:
        ui.write(_("You are not connected to any workspace\n"))
        return
    sharing_data = service.get(ui, repo).shareworkspace(
        ccutil.getreponame(repo), workspacename
    )
    ui.write(sharing_data["sharing_message"] + "\n")


def _resolveleaseworkspace(ui, repo, opts):
    workspacename = workspace.parseworkspace(ui, opts)
    if workspacename is not None:
        return workspacename

    workspacename = workspace.currentworkspace(repo)
    if workspacename is not None:
        return workspacename

    raise error.Abort(
        _(
            "the repo is not connected to any workspace, "
            "please provide the workspace"
        )
    )


def _parseleaseholder(opts):
    leaseholder = opts.get("holder", "").strip()
    if not leaseholder:
        raise error.Abort(_("please provide the lease holder with --holder"))
    return leaseholder


def _parseleasettlseconds(opts):
    rawttlseconds = opts.get("ttl_seconds", "")
    try:
        ttlseconds = int(rawttlseconds)
    except ValueError:
        raise error.Abort(
            _(
                "error: argument 'ttl-seconds': invalid int value: '{value}'".format(
                    value=rawttlseconds
                )
            )
        )
    if ttlseconds <= 0:
        raise error.Abort(_("error: argument 'ttl-seconds': must be greater than 0"))
    return ttlseconds


def _parsepositivelimit(opts, optname="limit"):
    rawlimit = opts.get(optname, "")
    if rawlimit in (None, ""):
        return None
    try:
        limit = int(rawlimit)
    except ValueError:
        raise error.Abort(
            _(
                "error: argument '{name}': invalid int value: '{value}'".format(
                    name=optname,
                    value=rawlimit,
                )
            )
        )
    if limit <= 0:
        raise error.Abort(
            _("error: argument '{name}': must be greater than 0".format(name=optname))
        )
    return limit


def _formatleaseexpiry(leaseexpiresat):
    return time.ctime(int(leaseexpiresat))


def _activeleaseinfo(winfo, now=None):
    leaseholder = getattr(winfo, "lease_holder", None)
    leaseexpiresat = getattr(winfo, "lease_expires_at", None)
    if not leaseholder or leaseexpiresat is None:
        return None

    now = int(time.time()) if now is None else now
    if int(leaseexpiresat) <= now:
        return None

    return _("leased by %s until %s") % (
        leaseholder,
        _formatleaseexpiry(leaseexpiresat),
    )


def _formatsnapshottime(timestamp):
    if timestamp is None:
        return None
    return time.ctime(int(timestamp))


def _sortsnapshots(snapshots):
    return sorted(
        snapshots,
        key=lambda snapshot: (
            int(snapshot.get("created_at") or 0),
            snapshot["commit"],
        ),
        reverse=True,
    )


def _iterworkspaceinfosnapshots(workspaceinfo, snapshots):
    workspaceversion = None
    workspacestate = None
    leaseholder = None
    leaseexpiresat = None
    if workspaceinfo:
        workspaceversion = workspaceinfo.version
        workspacestate = _("archived") if workspaceinfo.archived else _("active")
        leaseholder = workspaceinfo.lease_holder
        leaseexpiresat = workspaceinfo.lease_expires_at

    for snapshot in snapshots:
        labels = list(snapshot.get("labels", []))
        yield {
            "workspace_name": workspaceinfo.name if workspaceinfo else None,
            "workspace_version": workspaceversion,
            "workspace_state": workspacestate,
            "lease_holder": leaseholder,
            "lease_expires_at": leaseexpiresat,
            "commit": snapshot["commit"],
            "bubble_id": snapshot.get("bubble_id"),
            "created_at": snapshot.get("created_at"),
            "created_at_text": _formatsnapshottime(snapshot.get("created_at")),
            "bubble_expiration_timestamp": snapshot.get(
                "bubble_expiration_timestamp"
            ),
            "bubble_expiration_text": _formatsnapshottime(
                snapshot.get("bubble_expiration_timestamp")
            ),
            "author": snapshot.get("author"),
            "labels": labels,
            "labels_csv": ",".join(labels),
            "agent_id": snapshot.get("agent_id"),
            "reason": snapshot.get("reason"),
        }


def _syncworkspacesnapshotsifneeded(ui, repo, reponame, workspacename, snapshotids):
    current_workspace = workspace.currentworkspace(repo)
    if current_workspace != workspacename:
        return False

    ui.status(
        _("publishing local snapshot refs for the '%s' workspace for the '%s' repo\n")
        % (workspacename, reponame),
        component="commitcloud",
    )
    ret = _cloudsync(ui, repo, reason="publish workspace snapshots")
    if ret != 0:
        raise error.Abort(
            _("failed to publish local snapshot refs for workspace %s")
            % workspacename
        )
    return True


def _resolveworkspacesnapshot(
    ui,
    repo,
    reponame,
    workspacename,
    snapshotids,
    prefer_snapshottarget=True,
    _allowlocalsync=True,
):
    if len(snapshotids) > 1:
        raise error.Abort(_("expected at most one snapshot id"))

    serv = service.get(ui, repo)
    workspaceinfo = serv.getworkspace(reponame, workspacename)
    if workspaceinfo is None:
        raise error.Abort(_("unknown workspace: %s") % workspacename)

    cloudrefs = serv.getreferences(reponame, workspacename, 0)
    snapshots = _sortsnapshots(cloudrefs.snapshots or [])
    snapshotcommits = {
        baseservice.snapshotcommit(snapshot): baseservice.normalizesnapshot(snapshot)
        for snapshot in snapshots
    }

    if snapshotids:
        snapshotid = snapshotids[0]
        if snapshotid not in snapshotcommits:
            if _allowlocalsync and _syncworkspacesnapshotsifneeded(
                ui, repo, reponame, workspacename, snapshotids
            ):
                return _resolveworkspacesnapshot(
                    ui,
                    repo,
                    reponame,
                    workspacename,
                    snapshotids,
                    prefer_snapshottarget=prefer_snapshottarget,
                    _allowlocalsync=False,
                )
            raise error.Abort(
                _("unknown snapshot ref %s for workspace %s")
                % (snapshotid, workspacename)
            )
        return workspaceinfo, snapshotid, snapshotcommits[snapshotid]

    snapshottarget = getattr(workspaceinfo, "snapshot_target", None)
    if prefer_snapshottarget and snapshottarget is not None:
        if snapshottarget not in snapshotcommits:
            if _allowlocalsync and _syncworkspacesnapshotsifneeded(
                ui, repo, reponame, workspacename, (snapshottarget,)
            ):
                return _resolveworkspacesnapshot(
                    ui,
                    repo,
                    reponame,
                    workspacename,
                    snapshotids,
                    prefer_snapshottarget=prefer_snapshottarget,
                    _allowlocalsync=False,
                )
            raise error.Abort(
                _("workspace snapshot target %s is unknown for workspace %s")
                % (snapshottarget, workspacename)
            )
        return workspaceinfo, snapshottarget, snapshotcommits[snapshottarget]

    if not snapshots:
        if _allowlocalsync and _syncworkspacesnapshotsifneeded(
            ui, repo, reponame, workspacename, ()
        ):
            return _resolveworkspacesnapshot(
                ui,
                repo,
                reponame,
                workspacename,
                snapshotids,
                prefer_snapshottarget=prefer_snapshottarget,
                _allowlocalsync=False,
            )
        raise error.Abort(_("no snapshot refs found for workspace %s") % workspacename)

    snapshotid = baseservice.snapshotcommit(snapshots[0])
    return workspaceinfo, snapshotid, snapshotcommits[snapshotid]


def _resolveworkspacesnapshotid(
    ui, repo, reponame, workspacename, snapshotids, prefer_snapshottarget=True
):
    workspaceinfo, snapshotid, _snapshot = _resolveworkspacesnapshot(
        ui,
        repo,
        reponame,
        workspacename,
        snapshotids,
        prefer_snapshottarget=prefer_snapshottarget,
    )
    return workspaceinfo, snapshotid


def _resolveworkspaceexecutionsnapshotid(
    ui, repo, reponame, workspacename, snapshotids, workspaceinfo=None
):
    if len(snapshotids) > 1:
        raise error.Abort(_("expected at most one snapshot id"))

    serv = service.get(ui, repo)
    if workspaceinfo is None:
        workspaceinfo = serv.getworkspace(reponame, workspacename)
    if workspaceinfo is None:
        raise error.Abort(_("unknown workspace: %s") % workspacename)

    cloudrefs = serv.getreferences(reponame, workspacename, 0)
    snapshots = _sortsnapshots(cloudrefs.snapshots or [])
    snapshotcommits = {
        baseservice.snapshotcommit(snapshot) for snapshot in snapshots
    }

    if snapshotids:
        snapshotid = snapshotids[0]
        if snapshotid not in snapshotcommits:
            raise error.Abort(
                _("unknown snapshot ref %s for workspace %s")
                % (snapshotid, workspacename)
            )
        return workspaceinfo, snapshotid

    snapshotid = getattr(workspaceinfo, "last_materialized_snapshot", None)
    if snapshotid is None:
        raise error.Abort(
            _("no materialized snapshot recorded for workspace %s") % workspacename
        )
    if snapshotid not in snapshotcommits:
        raise error.Abort(
            _("last materialized snapshot %s is unknown for workspace %s")
            % (snapshotid, workspacename)
        )
    return workspaceinfo, snapshotid


def _extendworkspacesnapshotbubble(ui, repo, snapshot):
    bubble_id = snapshot.get("bubble_id") if snapshot is not None else None
    if bubble_id is None:
        return
    edenapi = getattr(repo, "edenapi", None)
    if edenapi is None:
        return
    ephemeralextend = getattr(edenapi, "ephemeralextend", None)
    if ephemeralextend is None:
        return
    ui.debug(
        "commitcloud: extending snapshot bubble %s for %s\n"
        % (bubble_id, snapshot.get("commit"))
    )
    try:
        ephemeralextend(int(bubble_id), None)
    except error.HttpError as e:
        if "not supported by the server" in str(e):
            ui.debug(
                "commitcloud: snapshot bubble extension unsupported by server for %s\n"
                % snapshot.get("commit")
            )
            return
        raise


def _isremotematerializablesnapshot(snapshotid):
    if len(snapshotid) != 64:
        return False
    try:
        int(snapshotid, 16)
    except ValueError:
        return False
    return True


def _should_skip_remote_snapshot_restore(serv, snapshotid, exc=None):
    from . import localservice

    if not isinstance(serv, localservice.LocalService):
        return False
    if not _isremotematerializablesnapshot(snapshotid):
        return True
    if exc is None:
        return False
    message = str(exc)
    return "Failed to find snapshot" in message or "not supported by the server" in message


def _restoreworkspacesnapshot(
    ui, repo, reponame, workspaceinfo, snapshotid, snapshot=None, clean=False
):
    ui.status(
        _("restoring snapshot %s from workspace %s for the '%s' repo\n")
        % (snapshotid, workspaceinfo.name, reponame),
        component="commitcloud",
    )

    from sapling.ext.snapshot import update as snapshotupdate

    serv = service.get(ui, repo)
    _extendworkspacesnapshotbubble(ui, repo, snapshot)
    try:
        if _isremotematerializablesnapshot(snapshotid):
            snapshotupdate.update(ui, repo, snapshotid, clean=clean)
        else:
            ui.debug(
                "commitcloud: snapshot %s is local-only; skipping remote snapshot restore\n"
                % snapshotid
            )
    except Exception as exc:
        if _should_skip_remote_snapshot_restore(serv, snapshotid, exc):
            ui.debug(
                "commitcloud: snapshot %s is not remotely restorable via local service; skipping restore\n"
                % snapshotid
            )
        else:
            raise
    return serv.updateworkspacematerialization(
        reponame,
        workspaceinfo.name,
        snapshotid,
        checkout_hostname=socket.gethostname(),
        checkout_unixname=(repo.ui.config("ui", "username") or repo.ui.config("ui", "user") or repo.ui.username()),
    )


def _requireactiveworkspacelease(workspaceinfo, workspacename, leaseholder):
    activelease = _activeleaseinfo(workspaceinfo)
    if activelease is None:
        raise error.Abort(
            _(
                "workspace %s is not actively leased; pass --allocate with --ttl-seconds or claim it first"
            )
            % workspacename
        )
    currentholder = getattr(workspaceinfo, "lease_holder", None)
    if currentholder != leaseholder:
        raise error.Abort(
            _("workspace %s is leased by %s, not %s")
            % (workspacename, currentholder, leaseholder)
        )


def _runworkspacecommand(ui, repo, commandargs):
    ui.status(
        _("running controller command in %s: %s\n")
        % (repo.root, " ".join(commandargs)),
        component="commitcloud",
    )
    try:
        return subprocess.call(commandargs, cwd=repo.root)
    except OSError as exc:
        ui.warn(_("controller command failed to launch: %s\n") % exc)
        return 127


@subcmd("claim|renew", workspace.workspaceopts + leaseholderopt + leasettlopt)
def cloudclaimworkspace(ui, repo, **opts):
    """claim or renew a Commit Cloud workspace lease"""

    workspacename = _resolveleaseworkspace(ui, repo, opts)
    leaseholder = _parseleaseholder(opts)
    ttlseconds = _parseleasettlseconds(opts)
    reponame = ccutil.getreponame(repo)
    winfo = service.get(ui, repo).claimworkspace(
        reponame,
        workspacename,
        leaseholder,
        ttlseconds,
    )
    syncstate.SyncState.setleaseholder(repo, workspacename, leaseholder)

    leaseline = _("workspace %s is now leased by %s") % (
        winfo.name,
        leaseholder,
    )
    if winfo.lease_expires_at is not None:
        leaseline += _(" until %s") % _formatleaseexpiry(winfo.lease_expires_at)
    ui.status(leaseline + "\n", component="commitcloud")


def _releaseworkspacelease(
    ui, repo, reponame, workspacename, leaseholder, *, serv=None
):
    if serv is None:
        serv = service.get(ui, repo)
    serv.releaseworkspace(reponame, workspacename, leaseholder)
    syncstate.SyncState.setleaseholder(repo, workspacename, None)
    ui.status(
        _("workspace %s lease released for %s\n") % (workspacename, leaseholder),
        component="commitcloud",
    )


@subcmd("release", workspace.workspaceopts + leaseholderopt)
def cloudreleaseworkspace(ui, repo, **opts):
    """release a Commit Cloud workspace lease"""

    workspacename = _resolveleaseworkspace(ui, repo, opts)
    leaseholder = _parseleaseholder(opts)
    reponame = ccutil.getreponame(repo)
    _releaseworkspacelease(ui, repo, reponame, workspacename, leaseholder)


@subcmd(
    "materialize",
    workspace.workspaceopts
    + allocatefirstopt
    + leaseholderopt
    + leasettlopt
    + agentidopt
    + policylabelopt
    + [
        (
            "",
            "latest",
            None,
            _("ignore the pinned workspace snapshot target and use the latest snapshot"),
        ),
        (
            "",
            "pin",
            None,
            _("persist the selected snapshot as the workspace snapshot target before restoring"),
        ),
        (
            "C",
            "clean",
            None,
            _("discard uncommitted changes and untracked files before restoring"),
        ),
    ],
    _("ID"),
)
def cloudmaterialize(ui, repo, *snapshotids, **opts):
    """resolve a workspace snapshot target and restore it"""

    checkauthenticated(ui, repo)

    workspacename = workspace.parseworkspaceordefault(ui, repo, opts)
    reponame = ccutil.getreponame(repo)
    use_latest = bool(opts.get("latest"))
    pin_target = bool(opts.get("pin"))
    lease_holder = opts.get("holder") or None
    ttl_seconds = opts.get("ttl_seconds") or None
    agent_id = opts.get("agent_id") or None
    policy_labels = tuple(opts.get("policy_label") or [])
    allocate_first = bool(opts.get("allocate")) or bool(
        lease_holder or ttl_seconds or agent_id or policy_labels
    )
    if use_latest and snapshotids:
        raise error.Abort(_("cannot combine --latest with an explicit snapshot id"))
    if bool(lease_holder) != bool(ttl_seconds):
        raise error.Abort(
            _("materialize allocation requires both --holder and --ttl-seconds")
        )
    if (agent_id or policy_labels) and not (lease_holder and ttl_seconds):
        raise error.Abort(
            _("materialize allocation metadata requires both --holder and --ttl-seconds")
        )

    serv = service.get(ui, repo)

    if allocate_first:
        ui.status(
            _("allocating the '%s' workspace for the '%s' repo\n")
            % (workspacename, reponame),
            component="commitcloud",
        )
        workspaceinfo = serv.allocateworkspace(
            reponame,
            workspacename,
            lease_holder=lease_holder,
            ttl_seconds=ttl_seconds,
            agent_id=agent_id,
            policy_labels=policy_labels,
        )
        _updatesyncstateworkspaceinfo(repo, workspacename, workspaceinfo, lease_holder)
        ui.status(
            _("workspace %s is ready for the '%s' repo\n")
            % (workspacename, reponame),
            component="commitcloud",
        )

    try:
        workspaceinfo, snapshotid, snapshot = _resolveworkspacesnapshot(
            ui,
            repo,
            reponame,
            workspacename,
            snapshotids,
            prefer_snapshottarget=not use_latest,
        )

        if pin_target and snapshotid != getattr(workspaceinfo, "snapshot_target", None):
            ui.status(
                _("pinning snapshot %s for the '%s' workspace for the '%s' repo\n")
                % (snapshotid, workspacename, reponame),
                component="commitcloud",
            )
            workspaceinfo = serv.updateworkspacesnapshot(
                reponame,
                workspacename,
                snapshotid,
            )
            ui.status(
                _("workspace %s snapshot target updated for the '%s' repo\n")
                % (workspaceinfo.name, reponame),
                component="commitcloud",
            )
            _writeworkspaceinfosummary(ui, workspaceinfo)
    except Exception:
        if allocate_first and lease_holder is not None:
            try:
                _releaseworkspacelease(
                    ui,
                    repo,
                    reponame,
                    workspacename,
                    lease_holder,
                    serv=serv,
                )
            except Exception as releaseexc:
                ui.warn(
                    _(
                        "failed to release workspace %s lease for %s after materialize setup failure: %s\n"
                    )
                    % (workspacename, lease_holder, releaseexc)
                )
        raise

    _restoreworkspacesnapshot(
        ui,
        repo,
        reponame,
        workspaceinfo,
        snapshotid,
        snapshot=snapshot,
        clean=opts.get("clean"),
    )


@subcmd(
    "restore-snapshot|run-snapshot",
    workspace.workspaceopts
    + [
        (
            "C",
            "clean",
            None,
            _("discard uncommitted changes and untracked files before restoring"),
        )
    ],
    _("ID"),
)
def cloudrestoresnapshot(ui, repo, *snapshotids, **opts):
    """restore the latest or specified Commit Cloud snapshot for a workspace"""

    checkauthenticated(ui, repo)

    workspacename = workspace.parseworkspaceordefault(ui, repo, opts)
    reponame = ccutil.getreponame(repo)
    workspaceinfo, snapshotid, snapshot = _resolveworkspacesnapshot(
        ui, repo, reponame, workspacename, snapshotids
    )
    _restoreworkspacesnapshot(
        ui,
        repo,
        reponame,
        workspaceinfo,
        snapshotid,
        snapshot=snapshot,
        clean=opts.get("clean"),
    )


@subcmd(
    "run-command",
    workspace.workspaceopts
    + allocatefirstopt
    + leaseholderopt
    + leasettlopt
    + agentidopt
    + policylabelopt
    + executionkindopt
    + [
        ("", "snapshot", "", _("explicit workspace snapshot to materialize"), _("ID")),
        (
            "",
            "latest",
            None,
            _("ignore the pinned workspace snapshot target and use the latest snapshot"),
        ),
        (
            "",
            "pin",
            None,
            _("persist the selected snapshot as the workspace snapshot target before restoring"),
        ),
        (
            "C",
            "clean",
            None,
            _("accepted for compatibility; run-command always restores cleanly before executing"),
        ),
    ],
    _("CMD ..."),
)
def cloudruncommand(ui, repo, *commandargs, **opts):
    """allocate, cleanly materialize, run a local command, record the result, and release the lease"""

    checkauthenticated(ui, repo)

    if not commandargs:
        raise error.Abort(_("run-command requires a command to execute after '--'"))

    workspacename = workspace.parseworkspaceordefault(ui, repo, opts)
    leaseholder = _parseleaseholder(opts)
    execution_kind = (opts.get("kind") or "").strip() or None
    if not execution_kind:
        raise error.Abort(_("run-command requires --kind"))

    reponame = ccutil.getreponame(repo)
    serv = service.get(ui, repo)
    requested_snapshot = (opts.get("snapshot") or "").strip() or None
    use_latest = bool(opts.get("latest"))
    pin_target = bool(opts.get("pin"))
    allocate_first = bool(opts.get("allocate")) or bool(
        opts.get("ttl_seconds") or opts.get("agent_id") or opts.get("policy_label")
    )
    if use_latest and requested_snapshot:
        raise error.Abort(_("cannot combine --latest with --snapshot"))

    agent_id = opts.get("agent_id") or None
    policy_labels = tuple(opts.get("policy_label") or [])

    if allocate_first:
        ttl_seconds = _parseleasettlseconds(opts)
        ui.status(
            _("allocating the '%s' workspace for the '%s' repo\n")
            % (workspacename, reponame),
            component="commitcloud",
        )
        workspaceinfo = serv.allocateworkspace(
            reponame,
            workspacename,
            lease_holder=leaseholder,
            ttl_seconds=ttl_seconds,
            agent_id=agent_id,
            policy_labels=policy_labels,
        )
        _updatesyncstateworkspaceinfo(repo, workspacename, workspaceinfo, leaseholder)
        ui.status(
            _("workspace %s is ready for the '%s' repo\n")
            % (workspacename, reponame),
            component="commitcloud",
        )
    else:
        workspaceinfo = serv.getworkspace(reponame, workspacename)
        if workspaceinfo is None:
            raise error.Abort(_("unknown workspace: %s") % workspacename)
        _requireactiveworkspacelease(workspaceinfo, workspacename, leaseholder)
        syncstate.SyncState.setleaseholder(repo, workspacename, leaseholder)

    snapshotids = (requested_snapshot,) if requested_snapshot else ()
    try:
        workspaceinfo, snapshotid, snapshot = _resolveworkspacesnapshot(
            ui,
            repo,
            reponame,
            workspacename,
            snapshotids,
            prefer_snapshottarget=not use_latest,
        )

        if pin_target and snapshotid != getattr(workspaceinfo, "snapshot_target", None):
            ui.status(
                _("pinning snapshot %s for the '%s' workspace for the '%s' repo\n")
                % (snapshotid, workspacename, reponame),
                component="commitcloud",
            )
            workspaceinfo = serv.updateworkspacesnapshot(
                reponame,
                workspacename,
                snapshotid,
            )
            ui.status(
                _("workspace %s snapshot target updated for the '%s' repo\n")
                % (workspaceinfo.name, reponame),
                component="commitcloud",
            )
    except Exception:
        try:
            _releaseworkspacelease(
                ui,
                repo,
                reponame,
                workspacename,
                leaseholder,
                serv=serv,
            )
        except Exception as releaseexc:
            ui.warn(
                _(
                    "failed to release workspace %s lease for %s after run-command setup failure: %s\n"
                )
                % (workspacename, leaseholder, releaseexc)
            )
        raise

    exitcode = 1
    execution_status = "failed"
    try:
        _restoreworkspacesnapshot(
            ui,
            repo,
            reponame,
            workspaceinfo,
            snapshotid,
            snapshot=snapshot,
            clean=True,
        )
        exitcode = _runworkspacecommand(ui, repo, commandargs)
        execution_status = "passed" if exitcode == 0 else "failed"
        ui.status(
            _("controller command exited with status %s\n") % exitcode,
            component="commitcloud",
        )
    finally:
        ui.status(
            _("recording %s=%s for snapshot %s in the '%s' workspace for the '%s' repo\n")
            % (
                execution_kind,
                execution_status,
                snapshotid,
                workspacename,
                reponame,
            ),
            component="commitcloud",
        )
        workspaceinfo = serv.updateworkspaceexecution(
            reponame,
            workspacename,
            snapshotid,
            execution_kind,
            execution_status,
        )
        ui.status(
            _("workspace %s execution result updated for the '%s' repo\n")
            % (workspaceinfo.name, reponame),
            component="commitcloud",
        )
        _releaseworkspacelease(
            ui,
            repo,
            reponame,
            workspacename,
            leaseholder,
            serv=serv,
        )
        workspaceinfo = serv.getworkspace(reponame, workspacename)
        if workspaceinfo is None:
            raise error.Abort(_("unknown workspace: %s") % workspacename)
        _writeworkspaceinfosummary(ui, workspaceinfo)

    return exitcode


@subcmd(
    "record-result",
    workspace.workspaceopts + executionkindopt + executionstatusopt + clearexecutionopt,
    _("ID"),
)
def cloudrecordresult(ui, repo, *snapshotids, **opts):
    """record build/test execution provenance for a Commit Cloud workspace"""

    checkauthenticated(ui, repo)

    workspacename = workspace.parseworkspaceordefault(ui, repo, opts)
    reponame = ccutil.getreponame(repo)
    clear = bool(opts.get("clear"))
    execution_kind = (opts.get("kind") or "").strip() or None
    execution_status = (opts.get("status") or "").strip() or None
    serv = service.get(ui, repo)

    if clear:
        if snapshotids or execution_kind or execution_status:
            raise error.Abort(
                _("cannot combine --clear with a snapshot id, --kind, or --status")
            )
        ui.status(
            _("clearing the recorded execution result for the '%s' workspace for the '%s' repo\n")
            % (workspacename, reponame),
            component="commitcloud",
        )
        workspaceinfo = serv.updateworkspaceexecution(
            reponame,
            workspacename,
            None,
            None,
            None,
        )
        ui.status(
            _("workspace %s execution result cleared for the '%s' repo\n")
            % (workspaceinfo.name, reponame),
            component="commitcloud",
        )
        _writeworkspaceinfosummary(ui, workspaceinfo)
        return

    if not execution_kind or not execution_status:
        raise error.Abort(_("record-result requires both --kind and --status"))

    workspaceinfo, snapshotid = _resolveworkspaceexecutionsnapshotid(
        ui,
        repo,
        reponame,
        workspacename,
        snapshotids,
    )
    ui.status(
        _("recording %s=%s for snapshot %s in the '%s' workspace for the '%s' repo\n")
        % (execution_kind, execution_status, snapshotid, workspacename, reponame),
        component="commitcloud",
    )
    workspaceinfo = serv.updateworkspaceexecution(
        reponame,
        workspacename,
        snapshotid,
        execution_kind,
        execution_status,
    )
    ui.status(
        _("workspace %s execution result updated for the '%s' repo\n")
        % (workspaceinfo.name, reponame),
        component="commitcloud",
    )
    _writeworkspaceinfosummary(ui, workspaceinfo)


@subcmd(
    "finalize",
    workspace.workspaceopts + leaseholderopt + executionkindopt + executionstatusopt,
    _("ID"),
)
def cloudfinalize(ui, repo, *snapshotids, **opts):
    """record an execution result and release the workspace lease"""

    checkauthenticated(ui, repo)

    workspacename = _resolveleaseworkspace(ui, repo, opts)
    leaseholder = _parseleaseholder(opts)
    reponame = ccutil.getreponame(repo)
    execution_kind = (opts.get("kind") or "").strip() or None
    execution_status = (opts.get("status") or "").strip() or None
    if not execution_kind or not execution_status:
        raise error.Abort(_("finalize requires both --kind and --status"))

    serv = service.get(ui, repo)
    workspaceinfo = serv.getworkspace(reponame, workspacename)
    if workspaceinfo is None:
        raise error.Abort(_("unknown workspace: %s") % workspacename)
    _requireactiveworkspacelease(workspaceinfo, workspacename, leaseholder)
    workspaceinfo, snapshotid = _resolveworkspaceexecutionsnapshotid(
        ui,
        repo,
        reponame,
        workspacename,
        snapshotids,
        workspaceinfo=workspaceinfo,
    )
    ui.status(
        _(
            "finalizing snapshot %s with %s=%s in the '%s' workspace for the '%s' repo\n"
        )
        % (snapshotid, execution_kind, execution_status, workspacename, reponame),
        component="commitcloud",
    )
    workspaceinfo = serv.updateworkspaceexecution(
        reponame,
        workspacename,
        snapshotid,
        execution_kind,
        execution_status,
    )
    ui.status(
        _("workspace %s execution result updated for the '%s' repo\n")
        % (workspaceinfo.name, reponame),
        component="commitcloud",
    )
    _releaseworkspacelease(
        ui,
        repo,
        reponame,
        workspacename,
        leaseholder,
        serv=serv,
    )
    workspaceinfo = serv.getworkspace(reponame, workspacename)
    if workspaceinfo is None:
        raise error.Abort(_("unknown workspace: %s") % workspacename)
    _writeworkspaceinfosummary(ui, workspaceinfo)


@subcmd(
    "snapshots",
    workspace.workspaceopts
    + [
        (
            "l",
            "limit",
            "",
            _("limit the number of snapshot refs to show"),
            _("NUM"),
        ),
    ]
    + cmdutil.templateopts,
)
def cloudsnapshots(ui, repo, **opts):
    """list snapshot refs tracked in a Commit Cloud workspace"""

    workspacename = workspace.parseworkspaceordefault(ui, repo, opts)
    limit = _parsepositivelimit(opts)
    templateoutput = opts.get("template") or opts.get("style")
    reponame = ccutil.getreponame(repo)
    serv = service.get(ui, repo)

    if not templateoutput:
        ui.status(
            _("fetching snapshot refs for the '%s' workspace for the '%s' repo\n")
            % (workspacename, reponame),
            component="commitcloud",
        )

    workspaceinfo = serv.getworkspace(reponame, workspacename)
    if workspaceinfo is None:
        raise error.Abort(_("unknown workspace: %s") % workspacename)

    cloudrefs = serv.getreferences(reponame, workspacename, 0)
    snapshots = _sortsnapshots(cloudrefs.snapshots or [])
    if limit is not None:
        snapshots = snapshots[:limit]

    if not templateoutput:
        ui.pager("cloud snapshots")
    with ui.formatter("cloudsnapshots", opts) as fm:
        if not snapshots:
            if fm.isplain():
                ui.status(
                    _("no snapshot refs found for workspace %s\n") % workspacename,
                    component="commitcloud",
                )
            return

        if fm.isplain():
            ui.write(
                ui.label(
                    _("the following commitcloud snapshot refs are available:\n"),
                    "bold",
                )
            )

        for item in _iterworkspaceinfosnapshots(workspaceinfo, snapshots):
            fm.startitem()
            fm.data(**item)
            if fm.isplain():
                suffixes = []
                if item["bubble_id"] is not None:
                    suffixes.append(_("bubble %s") % item["bubble_id"])
                if item["created_at_text"] is not None:
                    suffixes.append(_("created %s") % item["created_at_text"])
                if item["bubble_expiration_text"] is not None:
                    suffixes.append(_("expires %s") % item["bubble_expiration_text"])
                if item["author"]:
                    suffixes.append(_("author %s") % item["author"])
                if item["agent_id"]:
                    suffixes.append(_("agent %s") % item["agent_id"])
                if item["reason"]:
                    suffixes.append(_("reason %s") % item["reason"])
                if item["labels_csv"]:
                    suffixes.append(_("labels %s") % item["labels_csv"])
                suffix = "".join(_(" (%s)") % value for value in suffixes)
                fm.write("commit", "        %s", item["commit"])
                fm.plain("%s\n" % suffix)

        if fm.isplain():
            ui.status(
                _(
                    "run `@prog@ snapshot show <snapshot id>` to inspect a snapshot payload\n"
                )
            )


@subcmd("status")
def cloudstatus(ui, repo, **opts):
    """shows information about the state of the user's workspace"""

    workspacename = workspace.currentworkspace(repo)
    if workspacename is None:
        ui.write(_("You are not connected to any workspace\n"))
        return

    reponame = ccutil.getreponame(repo)
    serv = service.get(ui, repo)
    workspaceinfo = serv.getworkspace(reponame, workspacename)
    userworkspaceprefix = workspace.userworkspaceprefix(ui)
    if workspacename.startswith(userworkspaceprefix):
        # check it with the server
        if not workspaceinfo:
            ui.write(
                _(
                    "Workspace: %s (renamed or removed) (run `@prog@ cloud list` and switch to a different one)\n"
                )
                % ui.label(workspacename[len(userworkspaceprefix) :], "bold")
            )
        else:
            ui.write(
                _("Workspace: %s\n")
                % ui.label(workspacename[len(userworkspaceprefix) :], "bold")
            )

    ui.write(_("Raw Workspace Name: %s\n") % workspacename)
    if workspaceinfo:
        ui.write(
            _("Workspace State: %s\n")
            % (_("archived") if workspaceinfo.archived else _("active"))
        )
        ui.write(_("Workspace Version: %s\n") % workspaceinfo.version)
    if workspaceinfo and workspaceinfo.lease_holder:
        leaseline = _("Lease: %s") % workspaceinfo.lease_holder
        if workspaceinfo.lease_expires_at is not None:
            leaseline += _(" until %s") % _formatleaseexpiry(
                workspaceinfo.lease_expires_at
            )
        ui.write(leaseline + "\n")
    if workspaceinfo and getattr(workspaceinfo, "agent_id", None):
        ui.write(_("Workspace Agent: %s\n") % workspaceinfo.agent_id)
    if workspaceinfo:
        policylabels = list(getattr(workspaceinfo, "policy_labels", ()) or [])
        if policylabels:
            ui.write(_("Workspace Policy Labels: %s\n") % ",".join(policylabels))
        if getattr(workspaceinfo, "snapshot_target", None):
            ui.write(
                _("Workspace Snapshot Target: %s\n") % workspaceinfo.snapshot_target
            )
        if getattr(workspaceinfo, "last_materialized_snapshot", None):
            ui.write(
                _("Last Materialized Snapshot: %s\n")
                % workspaceinfo.last_materialized_snapshot
            )
        if getattr(workspaceinfo, "last_materialized_at", None) is not None:
            ui.write(
                _("Last Materialized At: %s\n")
                % time.ctime(int(workspaceinfo.last_materialized_at))
            )
        if getattr(workspaceinfo, "last_materialized_by", None):
            ui.write(
                _("Last Materialized By: %s\n") % workspaceinfo.last_materialized_by
            )
        if getattr(workspaceinfo, "last_materialized_checkout_hostname", None):
            ui.write(
                _("Last Materialized Checkout Hostname: %s\n")
                % workspaceinfo.last_materialized_checkout_hostname
            )
        if getattr(workspaceinfo, "last_materialized_checkout_unixname", None):
            ui.write(
                _("Last Materialized Checkout Unixname: %s\n")
                % workspaceinfo.last_materialized_checkout_unixname
            )
        if getattr(workspaceinfo, "last_execution_snapshot", None):
            ui.write(
                _("Last Execution Snapshot: %s\n")
                % workspaceinfo.last_execution_snapshot
            )
        if getattr(workspaceinfo, "last_execution_kind", None):
            ui.write(
                _("Last Execution Kind: %s\n") % workspaceinfo.last_execution_kind
            )
        if getattr(workspaceinfo, "last_execution_status", None):
            ui.write(
                _("Last Execution Status: %s\n")
                % workspaceinfo.last_execution_status
            )
        if getattr(workspaceinfo, "last_execution_at", None) is not None:
            ui.write(
                _("Last Execution At: %s\n")
                % time.ctime(int(workspaceinfo.last_execution_at))
            )
        if getattr(workspaceinfo, "last_execution_by", None):
            ui.write(
                _("Last Execution By: %s\n") % workspaceinfo.last_execution_by
            )

    backgroundnabled = background.autobackupenabled(repo)
    autosync = "ON" if backgroundnabled else "OFF"
    ui.write(_("Automatic Sync (on local changes): %s\n") % autosync)

    if backgroundnabled and subscription.testservicestatus(repo):
        ui.write(_("Automatic Sync via 'Scm Daemon' (on remote changes): ON\n"))
        logpath = util.expanduserpath(
            ui.config("commitcloud", "scm_daemon_log_path", "")
        )
        if logpath:
            ui.write(_("Scm Daemon Log Path: %s\n") % logpath)
    else:
        ui.write(_("Automatic Sync via 'Scm Daemon' (on remote changes): OFF\n"))

    logdir = ui.config("infinitepushbackup", "logdir", "")
    if logdir:
        user = util.getuser()
        if user:
            logpath = background.getlogfilename(logdir, user, ccutil.getreponame(repo))
            if logpath:
                ui.write(_("Background Backup Log Path (recent): %s\n") % logpath)

    state = syncstate.SyncState(repo, workspacename)

    ui.write(_("Last Sync Version: %s\n") % state.version)
    if state.maxage is not None:
        ui.write(_("Last Sync Maximum Commit Age: %s days\n") % state.maxage)
    ui.write(
        _("Last Sync Heads: %d (%d omitted)\n")
        % (len(state.heads), len(state.omittedheads))
    )
    ui.write(
        _("Last Sync Bookmarks: %d (%d omitted)\n")
        % (len(state.bookmarks), len(state.omittedbookmarks))
    )
    ui.write(_("Last Sync Remote Bookmarks: %d\n") % (len(state.remotebookmarks)))
    ui.write(_("Last Sync Snapshots: %d\n") % (len(state.snapshots)))

    ui.write(_("Last Sync Time: %s\n") % time.ctime(state.lastupdatetime))

    if repo.svfs.isfile(sync._syncstatusfile):
        status = repo.svfs.read(sync._syncstatusfile).decode()
    else:
        status = "Not logged"
    ui.write(_("Last Sync Status: %s\n") % status)


@command("debugcloudstatus", [])
def debugcloudstate(ui, repo, **opts):
    """Json output of the state of the user's commit cloud workspace"""
    helperkey = "commitcloud"
    workspacename = workspace.currentworkspace(repo)
    data = {}
    data["raw_workspace_name"] = workspace.currentworkspace(repo)
    if workspacename:
        state = syncstate.SyncState(repo, workspacename)
        data["sync_heads"] = state.heads
        data["sync_bookmarks"] = state.bookmarks
        data["sync_remote_bookmarks"] = state.remotebookmarks
        data["omitted_heads_len"] = len(state.omittedheads)
        data["omitted_bookmarks_len"] = len(state.omittedbookmarks)
        data["last_sync_time"] = state.lastupdatetime
    results = {helperkey: data}
    text = cmdutil.rendertemplate(ui, "{%s|json}" % helperkey, results)
    ui.write(text)
    return


@subcmd(
    "debugsearchworkspaces",
    [
        (
            "p",
            "prefix",
            "",
            _("use the given prefix for the workspace name"),
        ),
    ],
)
def debugsearchworkspaces(ui, repo, **opts):
    """search all workspaces for a given prefix"""

    workspacenameprefix = opts.get("prefix")
    if not workspacenameprefix:
        raise error.Abort(_("no prefix specified"))

    reponame = ccutil.getreponame(repo)

    ui.status(
        _("searching workspaces for the '%s' repo\n") % reponame,
        component="commitcloud",
    )

    serv = service.get(ui, repo)
    winfos = serv.getworkspaces(reponame, workspacenameprefix)
    if not winfos:
        ui.write(_("no workspaces found with the prefix %s\n") % workspacenameprefix)
        return

    ui.write(
        ui.label(_("the following commitcloud workspaces are available:\n"), "bold")
    )
    for winfo in winfos:
        ui.write(_("        %s\n") % (winfo.name))


@command("debugwaitbackup", [("", "timeout", "", "timeout value")])
def waitbackup(ui, repo, timeout):
    """wait for backup operations to complete"""
    try:
        if timeout:
            timeout = int(timeout)
        else:
            timeout = -1
    except ValueError:
        raise error.Abort("timeout should be integer")

    try:
        with lockmod.lock(
            repo.sharedvfs, backuplock.lockfilename, timeout=timeout, ui=ui
        ):
            pass
    except error.LockHeld as e:
        if e.errno == errno.ETIMEDOUT:
            raise error.Abort(_("timeout while waiting for backup"))
        raise


@command(
    "isbackedup",
    [
        ("r", "rev", [], _("show the specified revision or revset"), _("REV")),
        ("", "remote", None, _("check on the remote server")),
        ("", "json", None, _("output in json format instead of human-readable")),
    ],
)
def isbackedup(ui, repo, **opts):
    """check if commits have been backed up (DEPRECATED)

    If no revision are specified then it checks working copy parent.

    '@prog@ isbackedup' is deprecated in favour of '@prog@ cloud check'.
    """
    return cloudcheck(ui, repo, **opts)


@subcmd(
    "upload||backup",
    [
        ("r", "rev", [], _("revisions to upload to Commit Cloud")),
        (
            "f",
            "force",
            None,
            "reupload commits without checking what is present on the server",
        ),
        ("", "background", None, "run backup in background (DEPRECATED)"),
    ],
    _("[-r] REV..."),
)
def cloudupload(ui, repo, *revs, **opts):
    """upload draft commits using EdenApi Uploads

    Commits that have already been uploaded will be skipped.
    If no revision is specified, uploads all visible commits.
    """

    repo.ignoreautobackup = True

    revs = list(revs) + list(opts.get("rev", []))
    if revs:
        revs = scmutil.revrange(repo, revs)
    else:
        revs = None

    state = backupstate.BackupState(repo)

    uploaded, failed = upload.upload(
        repo, revs, force=opts.get("force"), localbackupstate=state
    )

    if failed:
        if len(failed) < 10:
            while failed:
                repo.ui.warn(
                    _("failed to upload %s\n") % nodemod.short(failed.pop()),
                    component="commitcloud",
                )
        else:
            repo.ui.warn(
                _("failed to upload %d commits\n") % len(failed),
                component="commitcloud",
            )
        return 2


# Register main command name as _pushbackup so we don't conflict with hotfix extension
# that adds back "pushbackup" command.
@command(
    "_pushbackup|pushbackup",
    [
        ("r", "rev", [], _("revisions to back up")),
        ("", "background", None, "run backup in background"),
    ],
    _("[-r REV...]"),
)
def pushbackup(ui, repo, *revs, **opts):
    """back up commits to commit cloud (DEPRECATED)

    Commits that have already been backed up will be skipped.

    If no revision is specified, backs up all visible commits.

    '@prog@ pushbackup' is deprecated in favour of '@prog@ cloud backup'.
    """
    return cloudupload(ui, repo, *revs, **opts)


@subcmd("tidyup", workspace.workspaceopts)
def cloudtidyup(ui, repo, **opts):
    """tidy up Commit Cloud workspace

    At the moment, this command only cleans up unnecessary remote bookmarks if they are old or expensive to fetch.
    """
    reponame = ccutil.getreponame(repo)
    workspacename = workspace.parseworkspaceordefault(ui, repo, opts)
    if workspacename is None:
        raise ccerror.WorkspaceError(ui, _("undefined workspace"))
    serv = service.get(ui, repo)
    ui.status(
        _("cleanup unnecessary remote bookmarks from the workspace %s for repo %s\n")
        % (workspacename, reponame),
        component="commitcloud",
    )
    serv.cleanupworkspace(reponame, workspacename)
    ui.status(_("cleanup completed\n"), component="commitcloud")


@subcmd(
    "import",
    [
        (
            "",
            "source-repo",
            "",
            _("repo associated with the workspace to import from"),
        ),
        (
            "",
            "destination-repo",
            "",
            _("repo associated with the workspace to import to"),
        ),
        (
            "",
            "wipe-source",
            None,
            _("empty the source workspace after the import is complete (ADVANCED)"),
        ),
    ]
    + move.srcdstworkspaceopts
    + pullopts,
)
def cloudimport(ui, repo, **opts):
    """translate commits that belong to another repo into the current repo, and add them to the destination workspace"""
    sourceworkspace, destinationworkspace, sourcerepo, destinationrepo = (
        megarepoimport.validateimportparams(ui, repo, opts)
    )

    currentworkspace = workspace.currentworkspace(repo)
    currentrepo = ccutil.getreponame(repo)
    if currentrepo != destinationrepo or currentworkspace != destinationworkspace:
        raise error.Abort(
            "workspace import must be ran from destination repo and destination workspace"
        )
    serv = service.get(ui, repo)
    megarepoimport.fetchworkspaces(
        ui,
        repo,
        sourceworkspace,
        destinationworkspace,
        sourcerepo,
        destinationrepo,
        serv,
    )

    start = util.timer()

    full = opts.get("full")
    cloudrefs = serv.getreferences(
        sourcerepo,
        sourceworkspace,
        0,
        clientinfo=service.makeclientinfo(
            repo, syncstate.SyncState(repo, sourceworkspace)
        ),
    )
    newheads, newbookmarks = megarepoimport.translateandpull(
        ui,
        repo,
        currentrepo,
        currentworkspace,
        sourceworkspace,
        destinationworkspace,
        sourcerepo,
        destinationrepo,
        serv,
        full,
        cloudrefs,
    )

    # verify we have the latest version of the destination workspace
    destcloudrefs = serv.getreferences(destinationrepo, destinationworkspace, 0)
    state = syncstate.SyncState(repo, destinationworkspace)

    if state.version != destcloudrefs.version:
        _cloudsync(ui, repo, workspace=currentworkspace)

    # Dedupe changes to avoid unnecessary updates
    uniquenewheads, uniquenewbookmarks, bookmarkstodelete = (
        megarepoimport.dedupechanges(
            ui, state.heads, newheads, state.bookmarks, newbookmarks
        )
    )

    serv.updatereferences(
        destinationrepo,
        destinationworkspace,
        state.version,
        newheads=uniquenewheads,
        newbookmarks=uniquenewbookmarks,
        oldbookmarks=bookmarkstodelete,
        leaseholder=state.leaseholder,
    )

    if currentrepo == destinationrepo and currentworkspace == destinationworkspace:
        _cloudsync(ui, repo, workspace=currentworkspace)

    if opts.get("wipe_source"):
        heads = cloudrefs.heads if cloudrefs.heads else []
        bookmarks = list(cloudrefs.bookmarks.keys()) if cloudrefs.bookmarks else []
        with progress.spinner(ui, _("wiping source workspace contents")):
            synced, cloudrefs = serv.updatereferences(
                sourcerepo,
                sourceworkspace,
                cloudrefs.version,
                oldheads=heads,
                newheads=None,
                oldbookmarks=bookmarks,
                newbookmarks=None,
                leaseholder=syncstate.SyncState(repo, sourceworkspace).leaseholder,
            )

    elapsed = util.timer() - start
    ui.status_err(_("finished in %0.2f sec\n") % elapsed)


@subcmd(
    "purge",
    [
        (
            "d",
            "date",
            "",
            _(
                "remove any heads older than the specified date (YYYY-MM-DD) or number of days (e.g. 30d)"
            ),
            _("DATE"),
        )
    ],
)
def cloudpurge(ui, repo, **opts):
    """purge commit cloud workspace

    At the moment, this command only cleans up indicated old heads from the workspace. For bookmarks use 'sl cloud tidyup'.
    """
    date = opts.get("date")
    if date == "":
        raise ccerror.WorkspaceError(ui, _("no date specified"))

    datematcher = util.matchdate("<" + date)

    reponame = ccutil.getreponame(repo)
    workspacename = workspace.currentworkspace(repo)

    if workspacename is None:
        raise ccerror.WorkspaceError(ui, _("undefined workspace"))

    serv = service.get(ui, repo)
    destcloudrefs = serv.getreferences(reponame, workspacename, 0)

    heads = destcloudrefs.headdates if destcloudrefs.headdates else []

    if len(heads) == 0:
        ui.status(_("no heads found, nothing to purge\n"), component="commitcloud")
        return

    heads_to_remove = [h for h, d in heads.items() if datematcher(d)]

    if len(heads_to_remove) == 0:
        ui.status(
            _("no heads found in date range provided, nothing to purge\n"),
            component="commitcloud",
        )
        return

    prompt_msg = _(
        "remove %s heads from before %s from your workspace?  (y/n)? $$ &Yes $$ &No\n"
    ) % (str(len(heads_to_remove)), date)

    if ui.promptchoice(prompt_msg, default=1) != 0:
        ui.status(_("purge aborted by user\n"), component="commitcloud")
        return

    move.moveorhide(
        repo,
        workspacename,
        heads_to_remove,
        [],
        [],
        dry_run=False,
    )

    ui.status(_("purge completed\n"), component="commitcloud")
