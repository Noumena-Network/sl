# Copyright (c) Meta Platforms, Inc. and affiliates.
#
# This software may be used and distributed according to the terms of the
# GNU General Public License version 2.


from sapling import bookmarks as saplingbookmarks
from sapling import commands, encoding, error, extensions, hg, node as nodemod, util
from sapling.bookmarks import ALL_BOOKMARK_KINDS
from sapling.i18n import _
from sapling.util import sortdict

from .util import scratchbranchmatcher


def extsetup(ui) -> None:
    bookcmd = extensions.wrapcommand(commands.table, "bookmark", _bookmarks)
    bookcmd[1].append(
        (
            "",
            "list-remote",
            None,
            "list remote bookmarks. "
            "Positional arguments are interpreted as wildcard patterns. "
            "Only allowed wildcard is '*' in the end of the pattern. "
            "If no positional arguments are specified then it will list "
            'the most "important" remote bookmarks. '
            "Otherwise it will list remote bookmarks "
            "that match at least one pattern "
            "",
        )
    )


def _bookmarks(orig, ui, repo, *names, **opts):
    pattern = opts.get("list_remote")
    delete = opts.get("delete")
    remotepath = opts.get("remote_path")
    path = ui.paths.getpath(remotepath or None, default=("default",))

    if pattern:
        if not names:
            raise error.Abort(
                "--list-remote requires a bookmark pattern",
                hint=_('use "@prog@ book" to get a list of your local bookmarks'),
            )
        else:
            # Use SaplingRemoteAPI for bookmark listing.
            # _http_bookmark_fetch only handles exact names;
            # _http_bookmark_patterns_fetch supports prefix patterns with '*'.
            usehttp = repo.ui.configbool("infinitepush", "httpbookmarks") and not any(
                n.endswith("*") for n in names
            )

            if usehttp and repo.nullableedenapi is not None:
                fetchedbookmarks = _http_bookmark_fetch(repo, names)
            elif (
                repo.ui.configbool("commitcloud", "httplistbookmarkpatterns", True)
                and repo.nullableedenapi is not None
            ):
                fetchedbookmarks = _http_bookmark_patterns_fetch(repo, names)
            else:
                destpath = path.pushloc or path.loc
                other = hg.peer(repo, opts, destpath)
                fetchedbookmarks = other.listkeyspatterns("bookmarks", patterns=names)
        _showbookmarks(ui, fetchedbookmarks, **opts)
        return
    elif delete and "remotenames" in extensions._extensions:
        with repo.wlock(), repo.lock(), repo.transaction("bookmarks"):
            existing_local_bms = set(repo._bookmarks.keys())
            existing_remote_bms = _getremotebookmarknames(repo)
            remote_bms = []
            other_bms = []
            scratchmatcher = scratchbranchmatcher(ui)
            for name in names:
                if name not in existing_local_bms and (
                    name in existing_remote_bms or scratchmatcher.match(name)
                ):
                    remote_bms.append(name)
                else:
                    other_bms.append(name)

            if len(remote_bms) > 0:
                _deleteremotebookmarks(ui, repo, remote_bms)

            if len(other_bms) > 0 or len(remote_bms) == 0:
                return orig(ui, repo, *other_bms, **opts)
    else:
        if matcher := repo.config.get.as_matcher("commitcloud", "ignored-bookmarks"):
            # As an optimization, skip background sync if we are only changing ignored bookmarks.
            for name in names + (opts.get("rename"),):
                if name == ".":
                    name = repo._activebookmark
                if name and not matcher.matches(name):
                    break
            else:
                repo.ignoreautobackup = True

        return orig(ui, repo, *names, **opts)


def _showbookmarks(ui, remotebookmarks, **opts) -> None:
    # Copy-paste from commands.py
    fm = ui.formatter("bookmarks", opts)
    for bmark, n in sorted(remotebookmarks.items()):
        fm.startitem()
        if not ui.quiet:
            fm.plain("   ")
        fm.write("bookmark", "%s", bmark)
        pad = " " * (25 - encoding.colwidth(bmark))
        fm.condwrite(not ui.quiet, "node", pad + " %s", n)
        fm.plain("\n")
    fm.end()


def _http_bookmark_fetch(repo, names) -> sortdict:
    bookmarks = repo.edenapi.bookmarks(names)
    return util.sortdict(((bm, n) for (bm, n) in bookmarks.items() if n is not None))


def _http_bookmark_patterns_fetch(repo, patterns) -> sortdict:
    """Fetch bookmarks matching patterns via SaplingRemoteAPI.

    Patterns can be exact bookmark names or prefix patterns ending with '*'.
    """
    try:
        bookmarks = repo.edenapi.listbookmarkpatterns(
            list(patterns),
            kinds=ALL_BOOKMARK_KINDS,
        )
    except error.HttpError as e:
        raise error.Abort(str(e))
    return util.sortdict(((bm, n) for (bm, n) in bookmarks.items() if n is not None))


def _getremotebookmarknames(repo) -> set[str]:
    return set(repo._remotenames["bookmarks"].keys())


def _deleteremotebookmarks(ui, repo, names) -> None:
    """Remove subscribed remote bookmark names from the local remotenames view."""
    remotebookmarks = repo._remotenames["bookmarks"]
    for name in names:
        if name not in remotebookmarks:
            raise error.Abort(_("remote bookmark '{}' does not exist").format(name))

    repo._remotenames.applychanges(
        {"bookmarks": {name: nodemod.nullhex for name in names}}
    )
