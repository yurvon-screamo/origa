"""Synthetic-dex tests for ``tauri/scripts/check_release_dex.py`` (uwuwu#2461).

The builder below emits the smallest dex the checker parses: header,
string/type/method ids, class defs, class data (uleb128-encoded methods
with diff indices, like a real dex) and code items. Method "has code"
is modelled the way R8 shells present: either ``code_off == 0`` or a
code item whose ``insns_size`` (u32 at code_off+12) is zero.
"""

from __future__ import annotations

import importlib.util
import struct
import zipfile
from pathlib import Path

import pytest

_REPO_ROOT = Path(__file__).resolve().parents[2]
_SPEC = importlib.util.spec_from_file_location(
    "check_release_dex", _REPO_ROOT / "tauri" / "scripts" / "check_release_dex.py"
)
assert _SPEC is not None and _SPEC.loader is not None
checker = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(checker)

SECURE = "Lnet/uwuwu/origa/SecureAuthKv;"
DECRYPT = "Lnet/uwuwu/origa/SecureAuthKv$DecryptException;"
SHARE = "Lnet/uwuwu/origa/ShareBuffer;"
MLKIT_OPTIONS = "Lcom/google/mlkit/vision/text/japanese/JapaneseTextRecognizerOptions;"
MLKIT_BUILDER = MLKIT_OPTIONS[:-1] + "$Builder;"
MLKIT_RECOGNITION = "Lcom/google/mlkit/vision/text/TextRecognition;"

# (method name, has_code) per class for a fully living dex.
LIVE_METHODS: dict[str, list[tuple[str, bool]]] = {
    SECURE: [("init", True), ("get", True), ("set", True), ("delete", True)],
    DECRYPT: [("<init>", True)],
    SHARE: [("takePending", True)],
    MLKIT_OPTIONS: [],
    MLKIT_BUILDER: [("<init>", True), ("build", True)],
    MLKIT_RECOGNITION: [("getClient", True)],
}


def _uleb128(value: int) -> bytes:
    out = bytearray()
    while True:
        byte = value & 0x7F
        value >>= 7
        if value:
            out.append(byte | 0x80)
        else:
            out.append(byte)
            return bytes(out)


def _code_item(has_code: bool) -> bytes:
    # registers_size, insns_size(u16), outs_size, tries_size,
    # debug_info_off, insns_size(u32 @+12), one insn unit.
    insns = 1 if has_code else 0
    return struct.pack("<HHHHIIH", 1, insns, 0, 0, 0, insns, 0x000E)


def build_dex(classes: dict[str, list[tuple[str, bool]]]) -> bytes:
    """Build a minimal dex holding the given classes/methods."""
    strings: list[str] = []

    def intern(text: str) -> int:
        if text not in strings:
            strings.append(text)
        return strings.index(text)

    type_ids: list[int] = []
    for descriptor in classes:
        type_ids.append(intern(descriptor))
    methods: list[tuple[int, str]] = []  # (type index, name)
    for class_pos, (descriptor, class_methods) in enumerate(classes.items()):
        for name, _ in class_methods:
            intern(name)
            methods.append((class_pos, name))
    # Method ids must be addressable in increasing (class, name) order
    # for the diff encoding below; sort by (class_idx, name_idx).
    methods.sort(key=lambda item: (item[0], strings.index(item[1])))
    method_pos = {item: pos for pos, item in enumerate(methods)}

    header_size = 112
    string_ids_off = header_size
    type_ids_off = string_ids_off + 4 * len(strings)
    method_ids_off = type_ids_off + 4 * len(type_ids)
    class_defs_off = method_ids_off + 8 * len(methods)
    cursor = class_defs_off + 32 * len(classes)

    string_data_off: list[int] = []
    string_blobs = bytearray()
    for text in strings:
        string_data_off.append(cursor + len(string_blobs))
        raw = text.encode("utf-8")
        string_blobs += _uleb128(len(text)) + raw + b"\x00"
    cursor += len(string_blobs)

    # Class data + code items are laid out per class; code offsets are
    # patched once the layout is known, so build in two passes via
    # placeholders resolved by length (uleb128 lengths are value-dependent
    # — pad code_offs to fixed 5-byte uleb128 by using large values? No:
    # compute code item offsets first, they do not depend on class data).
    code_blobs: dict[tuple[int, str], bytes] = {}
    code_offsets: dict[tuple[int, str], int] = {}
    # First compute total class-data size with code_off=0 widths is wrong
    # when a real offset needs more bytes; instead iterate to a fixpoint.
    for _ in range(4):
        class_data_blobs: list[bytes] = []
        for class_pos, (_, class_methods) in enumerate(classes.items()):
            ordered = sorted(
                class_methods, key=lambda item: method_pos[(class_pos, item[0])]
            )
            # Alternate direct (even positions) / virtual (odd) so the
            # per-list diff restart is exercised — a real dex sorts each
            # list by method_idx and diff-encodes from 0 per list.
            direct = ordered[0::2]
            virtual = ordered[1::2]
            body = bytearray()
            body += (
                _uleb128(0)
                + _uleb128(0)
                + _uleb128(len(direct))
                + _uleb128(len(virtual))
            )
            for group in (direct, virtual):
                previous = 0
                for name, has_code in group:
                    idx = method_pos[(class_pos, name)]
                    body += _uleb128(idx - previous) + _uleb128(0x1)  # public
                    offset = code_offsets.get((class_pos, name), 0) if has_code else 0
                    body += _uleb128(offset)
                    previous = idx
            class_data_blobs.append(bytes(body))
        class_data_start = cursor
        code_start = class_data_start + sum(len(b) for b in class_data_blobs)
        running = code_start
        new_offsets: dict[tuple[int, str], int] = {}
        new_blobs: dict[tuple[int, str], bytes] = {}
        for class_pos, (_, class_methods) in enumerate(classes.items()):
            for name, has_code in class_methods:
                if has_code:
                    blob = _code_item(True)
                    new_offsets[(class_pos, name)] = running
                    new_blobs[(class_pos, name)] = blob
                    running += len(blob)
        if new_offsets == code_offsets:
            code_blobs = new_blobs
            break
        code_offsets = new_offsets

    header = bytearray(header_size)
    header[0:8] = b"dex\n035\x00"
    total_size = cursor
    total_size += sum(len(b) for b in class_data_blobs)
    total_size += sum(len(b) for b in code_blobs.values())
    struct.pack_into("<I", header, 32, total_size)
    struct.pack_into("<I", header, 36, header_size)
    struct.pack_into("<I", header, 52, total_size)  # map_off (unused by checker)
    struct.pack_into("<I", header, 56, len(strings))
    struct.pack_into("<I", header, 60, string_ids_off if strings else 0)
    struct.pack_into("<I", header, 64, len(type_ids))
    struct.pack_into("<I", header, 68, type_ids_off if type_ids else 0)
    struct.pack_into("<I", header, 88, len(methods))
    struct.pack_into("<I", header, 92, method_ids_off if methods else 0)
    struct.pack_into("<I", header, 96, len(classes))
    struct.pack_into("<I", header, 100, class_defs_off if classes else 0)

    out = bytearray(header)
    for off in string_data_off:
        out += struct.pack("<I", off)
    for descriptor_idx in type_ids:
        out += struct.pack("<I", descriptor_idx)
    for class_idx, name in methods:
        out += struct.pack("<HHI", class_idx, 0, strings.index(name))
    for class_pos in range(len(classes)):
        class_data_off = class_data_start + sum(
            len(class_data_blobs[i]) for i in range(class_pos)
        )
        out += struct.pack("<8I", class_pos, 0x1, 0, 0, 0, 0, class_data_off, 0)
    out += string_blobs
    for blob in class_data_blobs:
        out += blob
    for blob in code_blobs.values():
        out += blob
    assert len(out) == total_size, (len(out), total_size)
    return bytes(out)


def write_archive(tmp_path: Path, dex_by_name: dict[str, bytes]) -> Path:
    archive = tmp_path / "test.apk"
    with zipfile.ZipFile(archive, "w") as zf:
        for name, blob in dex_by_name.items():
            zf.writestr(name, blob)
    return archive


def without_code(classes: dict[str, list[tuple[str, bool]]], descriptor: str) -> dict:
    copy = {key: list(value) for key, value in classes.items()}
    copy[descriptor] = [(name, False) for name, _ in copy[descriptor]]
    return copy


def test_living_dex_passes(tmp_path: Path) -> None:
    archive = write_archive(tmp_path, {"classes.dex": build_dex(LIVE_METHODS)})
    assert checker.check_archive(archive) == []


def test_empty_shell_secure_auth_kv_is_named(tmp_path: Path) -> None:
    dex = build_dex(without_code(LIVE_METHODS, SECURE))
    archive = write_archive(tmp_path, {"classes.dex": dex})
    errors = checker.check_archive(archive)
    assert any(SECURE in e and "get" in e for e in errors), errors


def test_missing_class_is_named(tmp_path: Path) -> None:
    classes = {k: v for k, v in LIVE_METHODS.items() if k != SHARE}
    archive = write_archive(tmp_path, {"classes.dex": build_dex(classes)})
    errors = checker.check_archive(archive)
    assert any(SHARE in e for e in errors), errors


def test_missing_decrypt_exception_is_named(tmp_path: Path) -> None:
    classes = {k: v for k, v in LIVE_METHODS.items() if k != DECRYPT}
    archive = write_archive(tmp_path, {"classes.dex": build_dex(classes)})
    errors = checker.check_archive(archive)
    assert any(DECRYPT in e for e in errors), errors


def test_missing_set_method_is_named(tmp_path: Path) -> None:
    classes = {k: list(v) for k, v in LIVE_METHODS.items()}
    classes[SECURE] = [item for item in classes[SECURE] if item[0] != "set"]
    archive = write_archive(tmp_path, {"classes.dex": build_dex(classes)})
    errors = checker.check_archive(archive)
    assert any(SECURE in e and "set" in e for e in errors), errors


def test_classes_in_second_dex_pass_via_union(tmp_path: Path) -> None:
    first = {SECURE: LIVE_METHODS[SECURE], DECRYPT: LIVE_METHODS[DECRYPT]}
    second = {k: v for k, v in LIVE_METHODS.items() if k not in first}
    archive = write_archive(
        tmp_path,
        {"classes.dex": build_dex(first), "classes2.dex": build_dex(second)},
    )
    assert checker.check_archive(archive) == []


def test_archive_without_dex_is_red(tmp_path: Path) -> None:
    archive = write_archive(tmp_path, {"AndroidManifest.xml": b"<xml/>"})
    errors = checker.check_archive(archive)
    assert errors and "no classes*.dex" in errors[0]


def test_missing_mlkot_class_is_named(tmp_path: Path) -> None:
    classes = {k: v for k, v in LIVE_METHODS.items() if k != MLKIT_BUILDER}
    archive = write_archive(tmp_path, {"classes.dex": build_dex(classes)})
    errors = checker.check_archive(archive)
    assert any(MLKIT_BUILDER in e for e in errors), errors


def test_mlkot_shell_is_named(tmp_path: Path) -> None:
    dex = build_dex(without_code(LIVE_METHODS, MLKIT_RECOGNITION))
    archive = write_archive(tmp_path, {"classes.dex": dex})
    errors = checker.check_archive(archive)
    assert any(MLKIT_RECOGNITION in e and "getClient" in e for e in errors), errors


def test_zero_insns_code_item_counts_as_shell(tmp_path: Path) -> None:
    # code_off != 0 but insns_size == 0: still an R8 shell shape.
    classes = {k: list(v) for k, v in LIVE_METHODS.items()}
    classes[SHARE] = [("takePending", False)]
    archive = write_archive(tmp_path, {"classes.dex": build_dex(classes)})
    errors = checker.check_archive(archive)
    assert any(SHARE in e and "takePending" in e for e in errors), errors


def test_aab_layout_dex_under_subdir_passes(tmp_path: Path) -> None:
    archive = write_archive(tmp_path, {"base/dex/classes.dex": build_dex(LIVE_METHODS)})
    assert checker.check_archive(archive) == []


if __name__ == "__main__":
    raise SystemExit(pytest.main([__file__, "-q"]))
