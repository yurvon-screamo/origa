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

# Required method bodies per class descriptor. A class listed with an
# empty method tuple must merely be present (ML Kit options class —
# the reflective contract is its nested $Builder + build()).
# DecryptException/$Builder constructors use the sentinel below:
# at least one `<init>` with code must exist.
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

DEX_NAME = re.compile(r"^classes\d*\.dex$")


def _uleb128(data: bytes, off: int) -> tuple[int, int]:
    result = 0
    shift = 0
    while True:
        byte = data[off]
        off += 1
        result |= (byte & 0x7F) << shift
        if byte < 0x80:
            return result, off
        shift += 7


def _u32(data: bytes, off: int) -> int:
    return struct.unpack_from("<I", data, off)[0]


def _string_at(data: bytes, off: int) -> str:
    _, pos = _uleb128(data, off)  # utf16_size, not needed for the ASCII contract names
    end = data.index(b"\x00", pos)
    return data[pos:end].decode("utf-8", "replace")


class DexView:
    """One parsed .dex: class descriptor -> {method name: has_code}."""

    def __init__(self, data: bytes) -> None:
        if len(data) < 112 or data[:3] != b"dex":
            raise ValueError("not a dex file (bad magic/short header)")
        self.data = data
        string_ids_off = _u32(data, 60)
        string_count = _u32(data, 56)
        self.strings = [
            _string_at(data, _u32(data, string_ids_off + 4 * i))
            for i in range(string_count)
        ]
        type_ids_off = _u32(data, 68)
        type_count = _u32(data, 64)
        self.types = [
            self.strings[_u32(data, type_ids_off + 4 * i)] for i in range(type_count)
        ]
        method_ids_off = _u32(data, 92)
        method_count = _u32(data, 88)
        # method_id_item: class_idx u16, proto_idx u16, name_idx u32.
        self.methods: list[tuple[int, str]] = []
        for i in range(method_count):
            base = method_ids_off + 8 * i
            class_idx = struct.unpack_from("<H", data, base)[0]
            name_idx = _u32(data, base + 4)
            self.methods.append((class_idx, self.strings[name_idx]))

        self.classes: dict[str, dict[str, bool]] = {}
        class_defs_off = _u32(data, 100)
        class_defs_count = _u32(data, 96)
        for i in range(class_defs_count):
            base = class_defs_off + 32 * i
            descriptor = self.types[_u32(data, base)]
            class_data_off = _u32(data, base + 24)
            self.classes[descriptor] = (
                self._parse_class_data(class_data_off) if class_data_off else {}
            )

    def _parse_class_data(self, off: int) -> dict[str, bool]:
        data = self.data
        pos = off
        sizes = []
        for _ in range(4):
            value, pos = _uleb128(data, pos)
            sizes.append(value)
        _, _, direct_count, virtual_count = sizes
        # encoded_field lists (static, then instance): idx_diff + access_flags.
        for _ in range(sizes[0] + sizes[1]):
            _, pos = _uleb128(data, pos)
            _, pos = _uleb128(data, pos)
        # encoded_method.method_idx is a diff from the previous encoded
        # method *within the same list* (the first entry of each list
        # carries the absolute index) — direct and virtual restart at 0.
        found: dict[str, bool] = {}
        for count in (direct_count, virtual_count):
            method_idx = 0
            for _ in range(count):
                diff, pos = _uleb128(data, pos)
                method_idx += diff
                _, pos = _uleb128(data, pos)  # access_flags
                code_off, pos = _uleb128(data, pos)
                _, name = self.methods[method_idx]
                has_code = code_off != 0 and _u32(data, code_off + 12) > 0
                # Overloads share a name; one living body is enough.
                found[name] = found.get(name, False) or has_code
        return found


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
