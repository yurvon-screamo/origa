#!/usr/bin/env python3
"""Release-dex gate for the reflective JNI/ML Kit classes (uwuwu#2461).

Classes resolved *by name only* from Rust (SecureAuthKv, ShareBuffer) or
from the device-ai plugin (ML Kit Japanese OCR options) have no static
call sites, so R8 can strip them or leave empty shells in release builds
while every host test stays green (#1903: SecureAuthKv shell, tester
canary caught it). This checker parses the dex files of an APK/AAB with
the stdlib only and fails when a contracted class is absent or a
required method has no code (`code_off == 0` or `insns_size == 0`) — the
R8 empty-shell shape.

Usage: check_release_dex.py <archive.apk|.aab>
Exit 0 = contract holds; 1 = a violation (one ::error:: line per finding).
"""

from __future__ import annotations

import re
import struct
import sys
import zipfile
from pathlib import Path
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _check_release_dex_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _uleb128,  # noqa: F401
    _u32,  # noqa: F401
    _string_at,  # noqa: F401
    DexView,  # noqa: F401
)
from _check_release_dex_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    ANY_INIT,  # noqa: F401
    REQUIRED,  # noqa: F401
    _collect_classes,  # noqa: F401
    _validate_contract,  # noqa: F401
)


# Required method bodies per class descriptor. A class listed with an
# empty method tuple must merely be present (ML Kit options class —
# the reflective contract is its nested $Builder + build()).
# DecryptException/$Builder constructors use the sentinel below:
# at least one `<init>` with code must exist.


DEX_NAME = re.compile(r"^classes\d*\.dex$")


def _read_dex_blobs(path: Path) -> tuple[list[tuple[str, bytes]], list[str]]:
    """(dex entries, errors): archive-level failures short-circuit the check."""
    if not zipfile.is_zipfile(path):
        return [], [f"{path}: not a zip archive (expected .apk/.aab)"]
    dex_blobs: list[tuple[str, bytes]] = []
    with zipfile.ZipFile(path) as archive:
        for name in archive.namelist():
            if DEX_NAME.match(Path(name).name):
                dex_blobs.append((name, archive.read(name)))
    if not dex_blobs:
        return [], [f"{path}: no classes*.dex entries — nothing to check"]
    return dex_blobs, []


def check_archive(path: Path) -> list[str]:
    """Return one error string per contract violation (empty = holds)."""
    dex_blobs, errors = _read_dex_blobs(path)
    if errors:
        return errors
    present, errors = _collect_classes(dex_blobs)
    return errors + _validate_contract(present)


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print("usage: check_release_dex.py <archive.apk|.aab>", file=sys.stderr)
        return 2
    errors = check_archive(Path(argv[1]))
    for error in errors:
        print(f"::error::{error}")
    if errors:
        return 1
    print("check_release_dex: reflective-class dex contract holds")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
