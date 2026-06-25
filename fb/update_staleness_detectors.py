#!/usr/bin/env python3
from __future__ import annotations

import sys
from pathlib import Path


def _repo_root() -> Path:
    cursor = Path(__file__).resolve()
    for candidate in cursor.parents:
        if (candidate / "tools" / "platform" / "ncode_staleness_detectors.py").exists():
            return candidate
    raise RuntimeError("unable to locate ncode repo root for staleness-detector backend")


try:
    from ncode_staleness_detectors import main as backend_main
except ModuleNotFoundError:
    repo_root = _repo_root()
    sys.path.insert(0, str(repo_root / "tools" / "platform"))
    from ncode_staleness_detectors import main as backend_main


if __name__ == "__main__":
    raise SystemExit(backend_main())
