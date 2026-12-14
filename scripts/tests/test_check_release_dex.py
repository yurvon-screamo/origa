"""Synthetic-dex tests for ``tauri/scripts/check_release_dex.py`` (uwuwu#2461).

The builder below emits the smallest dex the checker parses: header,
string/type/method ids, class defs, class data (uleb128-encoded methods
with diff indices, like a real dex) and code items. A method's state is
three-valued, mirroring the R8 shell shapes the checker must catch:
``True`` = live code item (``insns_size > 0``), ``False`` = ``code_off
== 0``, ``"zero"`` = code item present but ``insns_size == 0`` (u32 at
code_off+12) — the second half of the shell contract, pinned by
``test_zero_insns_code_item_counts_as_shell``.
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

# (method name, state) per class for a fully living dex.
# State: True = live body, False = code_off == 0, "zero" = insns_size == 0.
MethodState = bool | str
LIVE_METHODS: dict[str, list[tuple[str, MethodState]]] = {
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


def _code_item(live: bool) -> bytes:
    # registers_size, insns_size(u16), outs_size, tries_size,
    # debug_info_off, insns_size(u32 @+12), one insn unit.
    insns = 1 if live else 0
    return struct.pack("<HHHHIIH", 1, insns, 0, 0, 0, insns, 0x000E)


def build_dex(classes: dict[str, list[tuple[str, MethodState]]]) -> bytes:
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
                for name, state in group:
                    idx = method_pos[(class_pos, name)]
                    body += _uleb128(idx - previous) + _uleb128(0x1)  # public
                    # "zero" still points at a real code item; only False
                    # (code_off == 0) emits offset 0.
                    offset = (
                        code_offsets.get((class_pos, name), 0)
                        if state is not False
                        else 0
                    )
                    body += _uleb128(offset)
                    previous = idx
            class_data_blobs.append(bytes(body))
        class_data_start = cursor
        code_start = class_data_start + sum(len(b) for b in class_data_blobs)
        running = code_start
        new_offsets: dict[tuple[int, str], int] = {}
        new_blobs: dict[tuple[int, str], bytes] = {}
        for class_pos, (_, class_methods) in enumerate(classes.items()):
            for name, state in class_methods:
                if state is not False:
                    blob = _code_item(state is True)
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


def without_code(
    classes: dict[str, list[tuple[str, MethodState]]], descriptor: str
) -> dict:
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


def test_missing_mlkit_class_is_named(tmp_path: Path) -> None:
    classes = {k: v for k, v in LIVE_METHODS.items() if k != MLKIT_BUILDER}
    archive = write_archive(tmp_path, {"classes.dex": build_dex(classes)})
    errors = checker.check_archive(archive)
    assert any(MLKIT_BUILDER in e for e in errors), errors


def test_mlkit_shell_is_named(tmp_path: Path) -> None:
    dex = build_dex(without_code(LIVE_METHODS, MLKIT_RECOGNITION))
    archive = write_archive(tmp_path, {"classes.dex": dex})
    errors = checker.check_archive(archive)
    assert any(MLKIT_RECOGNITION in e and "getClient" in e for e in errors), errors


def test_zero_insns_code_item_counts_as_shell(tmp_path: Path) -> None:
    # code_off != 0 but insns_size == 0 ("zero" state): still an R8
    # shell shape, distinct from the code_off == 0 form pinned by the
    # without_code() shell cases above — this is the only case reaching
    # the checker's insns_size half of the contract.
    classes = {k: list(v) for k, v in LIVE_METHODS.items()}
    classes[SHARE] = [("takePending", "zero")]
    archive = write_archive(tmp_path, {"classes.dex": build_dex(classes)})
    errors = checker.check_archive(archive)
    assert any(SHARE in e and "takePending" in e for e in errors), errors


def test_aab_layout_dex_under_subdir_passes(tmp_path: Path) -> None:
    archive = write_archive(tmp_path, {"base/dex/classes.dex": build_dex(LIVE_METHODS)})
    assert checker.check_archive(archive) == []


def test_unparseable_dex_fails_closed(tmp_path: Path) -> None:
    # A dex the parser cannot read (truncated download, future dex
    # format) must be red with the file named — never a silent green:
    # the parse error short-circuits the contract verdict.
    archive = write_archive(tmp_path, {"classes.dex": build_dex(LIVE_METHODS)[:200]})
    errors = checker.check_archive(archive)
    assert any("unparseable dex" in e and "classes.dex" in e for e in errors), errors


def test_non_zip_archive_is_red(tmp_path: Path) -> None:
    archive = tmp_path / "test.apk"
    archive.write_bytes(b"this is not a zip archive")
    errors = checker.check_archive(archive)
    assert any("not a zip archive" in e for e in errors), errors


def test_cli_exit_codes_and_error_format(tmp_path: Path, capsys) -> None:
    # The CI step's contract is the process surface: exit 0 + plain
    # success line when the contract holds; exit 1 + one ::error:: line
    # per violation (naming the class) when it does not; exit 2 on
    # wrong argc. A future edit returning 0 on violations would let a
    # stripped release publish behind a green step.
    ok_archive = write_archive(tmp_path, {"classes.dex": build_dex(LIVE_METHODS)})
    assert checker.main(["check_release_dex.py", str(ok_archive)]) == 0
    out = capsys.readouterr().out
    assert "contract holds" in out and "::error::" not in out

    shell = build_dex(without_code(LIVE_METHODS, SHARE))
    bad_archive = write_archive(tmp_path, {"classes.dex": shell})
    assert checker.main(["check_release_dex.py", str(bad_archive)]) == 1
    lines = capsys.readouterr().out.splitlines()
    assert lines and all(line.startswith("::error::") for line in lines), lines
    assert any(SHARE in line for line in lines)

    assert checker.main(["check_release_dex.py"]) == 2


def test_dex_steps_guard_the_uploads() -> None:
    # NFT-1 publish-blocking lives in step wiring (uwuwu#2461): the dex
    # step must precede its upload (a red step skips the upload), and
    # neither upload may carry `if: always()` — that would publish a
    # stripped artifact behind a red check. The AAB step keeps the
    # chain's tag-only blocking posture (owner decision 2A).
    workflow = (_REPO_ROOT / ".github" / "workflows" / "_build-tauri.yml").read_text(
        encoding="utf-8"
    )

    apk_dex = workflow.index("Verify release dex reflective contract (APK)")
    apk_upload = workflow.index("- name: Upload Android APK")
    assert apk_dex < apk_upload
    assert "if: always()" not in workflow[apk_upload : apk_upload + 200]

    aab_dex = workflow.index("Verify release dex reflective contract (AAB)")
    aab_upload = workflow.index("- name: Upload Android AAB")
    assert aab_dex < aab_upload
    assert "if: always()" not in workflow[aab_upload : aab_upload + 200]
    aab_step = workflow[aab_dex:aab_upload]
    assert "continue-on-error:" in aab_step
    assert "github.ref_type != 'tag'" in aab_step


if __name__ == "__main__":
    raise SystemExit(pytest.main([__file__, "-q"]))
