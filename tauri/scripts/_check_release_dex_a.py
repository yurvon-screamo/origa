"""Part of check_release_dex.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _check_release_dex_a_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _uleb128,  # noqa: F401
    _u32,  # noqa: F401
    _string_at,  # noqa: F401
    DexView,  # noqa: F401
)
