"""Part of check_release_dex.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import struct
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

ANY_INIT = "<init> (any)"

REQUIRED: dict[str, tuple[str, ...]] = {
    "Lnet/uwuwu/origa/SecureAuthKv;": ("init", "get", "set", "delete"),
    "Lnet/uwuwu/origa/SecureAuthKv$DecryptException;": (ANY_INIT,),
    "Lnet/uwuwu/origa/ShareBuffer;": ("takePending",),
    "Lcom/google/mlkit/vision/text/japanese/JapaneseTextRecognizerOptions;": (),
    "Lcom/google/mlkit/vision/text/japanese/JapaneseTextRecognizerOptions$Builder;": (
        ANY_INIT,
        "build",
    ),
    "Lcom/google/mlkit/vision/text/TextRecognition;": ("getClient",),
}


def _collect_classes(
    dex_blobs: list[tuple[str, bytes]],
) -> tuple[dict[str, dict[str, bool]], list[str]]:
    """Union of class -> {method: has_code} over all dex files (multidex)."""
    present: dict[str, dict[str, bool]] = {}
    errors: list[str] = []
    for name, blob in dex_blobs:
        try:
            view = DexView(blob)
        except (ValueError, IndexError, struct.error) as exc:
            errors.append(f"{name}: unparseable dex ({exc})")
            continue
        for descriptor, methods in view.classes.items():
            merged = present.setdefault(descriptor, {})
            for method, has_code in methods.items():
                merged[method] = merged.get(method, False) or has_code
    return present, errors


def _validate_contract(present: dict[str, dict[str, bool]]) -> list[str]:
    errors: list[str] = []
    for descriptor, required in REQUIRED.items():
        if descriptor not in present:
            errors.append(f"{descriptor}: class absent from dex (R8 stripped it?)")
            continue
        methods = present[descriptor]
        for method in required:
            if method == ANY_INIT:
                if not methods.get("<init>", False):
                    errors.append(f"{descriptor}: no <init> with code (empty shell?)")
            elif method not in methods:
                errors.append(f"{descriptor}: method {method} absent")
            elif not methods[method]:
                errors.append(
                    f"{descriptor}: method {method} has no code (empty shell?)"
                )
    return errors
