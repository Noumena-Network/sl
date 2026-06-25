# Copyright (c) Meta Platforms, Inc. and affiliates.
#
# This software may be used and distributed according to the terms of the
# GNU General Public License version 2.

import importlib.util
import sys
import types
import unittest
from pathlib import Path


SCM_ROOT = Path(__file__).resolve().parents[1]
COMMITCLOUD_DIR = SCM_ROOT / "sapling" / "ext" / "commitcloud"


def _load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


def _install_stub_modules():
    bindings = types.ModuleType("bindings")
    bindings.clientinfo = types.SimpleNamespace()
    sys.modules["bindings"] = bindings

    sapling_pkg = types.ModuleType("sapling")
    sapling_pkg.__path__ = []
    sys.modules["sapling"] = sapling_pkg

    graphmod = types.ModuleType("sapling.graphmod")
    graphmod.CHANGESET = "changeset"
    graphmod.GRANDPARENT = "grandparent"
    graphmod.PARENT = "parent"
    sys.modules["sapling.graphmod"] = graphmod

    node_mod = types.ModuleType("sapling.node")
    node_mod.hex = lambda value: value.hex() if hasattr(value, "hex") else str(value)
    sys.modules["sapling.node"] = node_mod

    i18n = types.ModuleType("sapling.i18n")
    i18n._ = lambda message: message
    sys.modules["sapling.i18n"] = i18n

    error_mod = types.ModuleType("sapling.error")

    class Abort(Exception):
        pass

    error_mod.Abort = Abort
    sys.modules["sapling.error"] = error_mod

    ext_pkg = types.ModuleType("sapling.ext")
    ext_pkg.__path__ = []
    sys.modules["sapling.ext"] = ext_pkg

    commitcloud_pkg = types.ModuleType("sapling.ext.commitcloud")
    commitcloud_pkg.__path__ = [str(COMMITCLOUD_DIR)]
    sys.modules["sapling.ext.commitcloud"] = commitcloud_pkg


_install_stub_modules()
_load_module(
    "sapling.ext.commitcloud.error",
    COMMITCLOUD_DIR / "error.py",
)
baseservice = _load_module(
    "sapling.ext.commitcloud.baseservice",
    COMMITCLOUD_DIR / "baseservice.py",
)
saplingremoteapiservice = _load_module(
    "sapling.ext.commitcloud.saplingremoteapiservice",
    COMMITCLOUD_DIR / "saplingremoteapiservice.py",
)


class _FakeUi:
    def debug(self, *args, **kwargs):
        return None

    def label(self, value, _label):
        return value

    def config(self, _section, _name):
        return None

    def log(self, *args, **kwargs):
        return None


class _FakeEdenApi:
    def __init__(self):
        self.last_request = None
        self.workspace_data = None

    def cloudupdateworkspacedraftcursor(self, request):
        self.last_request = request
        self.workspace_data = {
            "name": request["workspace"],
            "archived": False,
            "version": 9,
            "owner": "alice",
            "created_at": 1111,
            "lease_holder": "agent-a",
            "lease_expires_at": 2222,
            "agent_id": "agent-a",
            "policy_labels": ["draft"],
            "shared_actor_ids": ["USER:bob"],
            "draft_lease_epoch": request["draft_lease_epoch"],
            "draft_current_view_id": bytes(request["draft_current_view_id"]),
            "draft_current_operation_id": bytes(request["draft_current_operation_id"]),
            "draft_state_root": request["draft_state_root"],
            "draft_state_bundle": request["draft_state_bundle"],
        }
        return self.workspace_data

    def cloudworkspace(self, workspace, reponame):
        assert self.workspace_data is not None
        assert workspace == self.workspace_data["name"]
        return {"data": {"Ok": self.workspace_data}}


class _FakeRepo:
    def __init__(self, edenapi):
        self._edenapi = edenapi

    def edenapiwithcapabilities(self, capabilities):
        if capabilities != ["commit-cloud"]:
            raise AssertionError(f"unexpected capabilities: {capabilities}")
        return self._edenapi


class CommitCloudDraftCursorRoundTripTest(unittest.TestCase):
    def test_update_workspace_draft_cursor_round_trips_root_and_cursor(self):
        edenapi = _FakeEdenApi()
        service = saplingremoteapiservice.SaplingRemoteAPIService(
            _FakeUi(),
            _FakeRepo(edenapi),
        )

        updated = service.updateworkspacedraftcursor(
            "repo",
            "user/alice/ws-a",
            7,
            bytes.fromhex("44" * 32),
            bytes.fromhex("55" * 32),
            8,
            bytes.fromhex("66" * 32),
            bytes.fromhex("77" * 32),
            "blake2b:draft-state-root-8",
            b"semantic-sidecar-v1",
        )

        self.assertEqual(edenapi.last_request["draft_state_root"], "blake2b:draft-state-root-8")
        self.assertEqual(edenapi.last_request["draft_state_bundle"], b"semantic-sidecar-v1")
        self.assertEqual(updated.draft_lease_epoch, 8)
        self.assertEqual(updated.draft_current_view_id, "66" * 32)
        self.assertEqual(updated.draft_current_operation_id, "77" * 32)
        self.assertEqual(updated.draft_state_root, "blake2b:draft-state-root-8")
        self.assertEqual(updated.draft_state_bundle, b"semantic-sidecar-v1")

        fetched = service.getworkspace("repo", "user/alice/ws-a")
        self.assertEqual(fetched.draft_lease_epoch, 8)
        self.assertEqual(fetched.draft_current_view_id, "66" * 32)
        self.assertEqual(fetched.draft_current_operation_id, "77" * 32)
        self.assertEqual(fetched.draft_state_root, "blake2b:draft-state-root-8")
        self.assertEqual(fetched.draft_state_bundle, b"semantic-sidecar-v1")


if __name__ == "__main__":
    unittest.main()
