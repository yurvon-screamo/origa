"""Contract tests for the bundle localization carriers (uwuwu #3239).

The App Store builds its "Languages" field from the localizations a bundle
declares. Two carriers declare them:

- iOS: `tauri/gen/apple/project.yml` (`CFBundleLocalizations`) and
  `tauri/gen/apple/Resources/<lang>.lproj/InfoPlist.strings`;
- macOS: `tauri/MacOS-Info.plist` (`CFBundleLocalizations`) and
  `tauri/resources/<lang>.lproj/InfoPlist.strings` (wired through
  `bundle.resources` in `tauri/tauri.conf.json`).

The contract pinned here:

- the declared locale set equals the UI locale set (`origa_ui/locales/*.json`);
- every `InfoPlist.strings` carries exactly the `NS*UsageDescription` keys of
  the carrier's main plist, with a non-empty value;
- `project.yml` lists the Resources folder as a target source, and
  `bundle.resources` maps every macOS strings file into `<lang>.lproj/`.

`scripts/pyproject.toml` has no YAML parser and the run is `--frozen`, so
`project.yml` is read with a regex over the `CFBundleLocalizations` line.
"""

from __future__ import annotations

import importlib.util
import io
import json
import plistlib
import re
import zipfile
from pathlib import Path

import pytest

_REPO_ROOT = Path(__file__).resolve().parents[2]

_IOS_YML = _REPO_ROOT / "tauri" / "gen" / "apple" / "project.yml"
_IOS_PLIST = _REPO_ROOT / "tauri" / "gen" / "apple" / "origa-app_iOS" / "Info.plist"
_IOS_STRINGS_DIR = _REPO_ROOT / "tauri" / "gen" / "apple" / "Resources"
_MAC_PLIST = _REPO_ROOT / "tauri" / "MacOS-Info.plist"
_MAC_STRINGS_DIR = _REPO_ROOT / "tauri" / "resources"
_TAURI_CONF = _REPO_ROOT / "tauri" / "tauri.conf.json"
_UI_LOCALES_DIR = _REPO_ROOT / "origa_ui" / "locales"

_USAGE_KEY_RE = re.compile(r"^NS\w*UsageDescription$")
_STRINGS_ENTRY_RE = re.compile(r'^"([^"]+)"\s*=\s*"(.*)"\s*;', re.MULTILINE)


def _ui_locales() -> set[str]:
    return {p.stem for p in _UI_LOCALES_DIR.glob("*.json")}


def _yml_localizations(text: str) -> list[str]:
    # Accept both the inline form `[en, ru]` and the block form with `- en` items.
    match = re.search(r"CFBundleLocalizations:\s*\[([^\]]*)\]", text)
    if match:
        return [
            item.strip().strip("'\"")
            for item in match.group(1).split(",")
            if item.strip()
        ]
    match = re.search(r"CFBundleLocalizations:\s*\n((?:\s+-\s*\S+\s*\n)+)", text)
    if match:
        return re.findall(r"-\s*(\S+)", match.group(1))
    return []


def _strings_keys(path: Path) -> dict[str, str]:
    text = path.read_bytes().decode("utf-8-sig")
    return dict(_STRINGS_ENTRY_RE.findall(text))


def _lproj_locales(directory: Path) -> set[str]:
    return {p.stem for p in directory.glob("*.lproj")}


def _usage_keys(plist_path: Path) -> set[str]:
    with plist_path.open("rb") as fh:
        return {k for k in plistlib.load(fh) if _USAGE_KEY_RE.match(k)}


def test_ui_locale_set_is_the_declared_set() -> None:
    assert _ui_locales() == {"en", "ru", "ko", "vi"}


def test_ios_project_declares_every_ui_locale() -> None:
    assert (
        set(_yml_localizations(_IOS_YML.read_text(encoding="utf-8"))) == _ui_locales()
    )


def test_macos_plist_declares_every_ui_locale() -> None:
    with _MAC_PLIST.open("rb") as fh:
        localizations = plistlib.load(fh).get("CFBundleLocalizations", [])
    assert set(localizations) == _ui_locales()


@pytest.mark.parametrize(
    ("carrier", "plist_path", "strings_dir"),
    [("ios", _IOS_PLIST, _IOS_STRINGS_DIR), ("macos", _MAC_PLIST, _MAC_STRINGS_DIR)],
)
def test_strings_folder_covers_every_ui_locale(
    carrier, plist_path, strings_dir
) -> None:
    assert _lproj_locales(strings_dir) == _ui_locales(), carrier


@pytest.mark.parametrize(
    ("carrier", "plist_path", "strings_dir"),
    [("ios", _IOS_PLIST, _IOS_STRINGS_DIR), ("macos", _MAC_PLIST, _MAC_STRINGS_DIR)],
)
@pytest.mark.parametrize("lang", ["en", "ru", "ko", "vi"])
def test_strings_file_matches_the_plist_usage_keys(
    carrier, plist_path, strings_dir, lang
) -> None:
    entries = _strings_keys(strings_dir / f"{lang}.lproj" / "InfoPlist.strings")
    assert set(entries) == _usage_keys(plist_path), carrier
    assert all(value.strip() for value in entries.values()), (carrier, lang)


def test_en_strings_repeat_the_plist_text() -> None:
    for plist_path, strings_dir in (
        (_IOS_PLIST, _IOS_STRINGS_DIR),
        (_MAC_PLIST, _MAC_STRINGS_DIR),
    ):
        with plist_path.open("rb") as fh:
            plist_text = {
                k: v for k, v in plistlib.load(fh).items() if _USAGE_KEY_RE.match(k)
            }
        assert (
            _strings_keys(strings_dir / "en.lproj" / "InfoPlist.strings") == plist_text
        )


def test_project_yml_ships_the_resources_folder() -> None:
    # The Resources folder belongs to the iOS target, not the template or the extension.
    ios_target = _IOS_YML.read_text(encoding="utf-8").split("  origa-app_iOS:", 1)[1]
    assert re.search(r"^\s+- path: Resources\s*$", ios_target, re.MULTILINE)


def test_tauri_conf_maps_every_macos_strings_file() -> None:
    conf = json.loads(_TAURI_CONF.read_text(encoding="utf-8"))
    resources = conf["bundle"]["resources"]
    for lang in sorted(_ui_locales()):
        rel = f"{lang}.lproj/InfoPlist.strings"
        assert resources.get(f"resources/{rel}") == rel, lang


# --- CI gate: .github/scripts/check_bundle_localizations.py -------------------
#
# The script runs inside the Apple workflow against the built `.app` (macOS) or
# the `.ipa` payload (iOS). A missing bundle fails loudly; the cases below run
# it on synthetic bundles through the same `main()`.

_SCRIPT = _REPO_ROOT / ".github" / "scripts" / "check_bundle_localizations.py"
_spec = importlib.util.spec_from_file_location("check_bundle_localizations", _SCRIPT)
gate = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(gate)

_EXPECTED_LOCALES = ("en", "ru", "ko", "vi")
_MAC_KEYS = ("NSMicrophoneUsageDescription", "NSSpeechRecognitionUsageDescription")
_IOS_KEYS = _MAC_KEYS + ("NSCameraUsageDescription", "NSPhotoLibraryUsageDescription")


def _write_strings(path: Path, keys) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("".join(f'"{key}" = "x";\n' for key in keys), encoding="utf-8")


def _make_mac_app(
    root: Path, locales=_EXPECTED_LOCALES, plist_locales=_EXPECTED_LOCALES
) -> Path:
    app = root / "Origa.app"
    (app / "Contents").mkdir(parents=True, exist_ok=True)
    info = {
        "CFBundleIdentifier": "net.uwuwu.origa",
        "NSMicrophoneUsageDescription": "x",
        "NSSpeechRecognitionUsageDescription": "x",
    }
    if plist_locales is not None:
        info["CFBundleLocalizations"] = list(plist_locales)
    with (app / "Contents" / "Info.plist").open("wb") as fh:
        plistlib.dump(info, fh)
    for lang in locales:
        _write_strings(
            app / "Contents" / "Resources" / f"{lang}.lproj" / "InfoPlist.strings",
            _MAC_KEYS,
        )
    return app


def _make_ipa(
    root: Path,
    locales=_EXPECTED_LOCALES,
    plist_locales=_EXPECTED_LOCALES,
    keys=_IOS_KEYS,
) -> Path:
    payload = root / "payload"
    app = payload / "Origa.app"
    app.mkdir(parents=True, exist_ok=True)
    info = {"CFBundleIdentifier": "net.uwuwu.origa"}
    if plist_locales is not None:
        info["CFBundleLocalizations"] = list(plist_locales)
    (app / "Info.plist").write_bytes(plistlib.dumps(info))
    for lang in locales:
        _write_strings(app / f"{lang}.lproj" / "InfoPlist.strings", keys)
    ipa = root / "Origa.ipa"
    with zipfile.ZipFile(ipa, "w") as archive:
        for path in sorted(payload.rglob("*")):
            if path.is_file():
                archive.write(path, path.relative_to(root))
    return ipa


def _run(argv: list[str]) -> tuple[int, str]:
    out = io.StringIO()
    code = gate.main(argv, stream=out)
    return code, out.getvalue()


def test_gate_accepts_a_complete_mac_app(tmp_path: Path) -> None:
    app = _make_mac_app(tmp_path)
    code, log = _run(["--app", str(app)])
    assert code == 0, log


def test_gate_accepts_a_complete_ipa(tmp_path: Path) -> None:
    ipa = _make_ipa(tmp_path)
    code, log = _run(["--ipa", str(ipa)])
    assert code == 0, log


def test_gate_names_the_missing_lproj(tmp_path: Path) -> None:
    app = _make_mac_app(tmp_path, locales=("en", "ru", "ko"))
    code, log = _run(["--app", str(app)])
    assert code == 1
    assert "vi.lproj" in log


def test_gate_names_a_missing_plist_key(tmp_path: Path) -> None:
    app = _make_mac_app(tmp_path, plist_locales=None)
    code, log = _run(["--app", str(app)])
    assert code == 1
    assert "CFBundleLocalizations" in log


def test_gate_names_a_locale_absent_from_the_plist(tmp_path: Path) -> None:
    app = _make_mac_app(tmp_path, plist_locales=("en", "ru", "ko"))
    code, log = _run(["--app", str(app)])
    assert code == 1
    assert "CFBundleLocalizations: vi" in log


def test_gate_names_an_empty_strings_file(tmp_path: Path) -> None:
    ipa = _make_ipa(tmp_path, keys=())
    code, log = _run(["--ipa", str(ipa)])
    assert code == 1
    assert "NSCameraUsageDescription" in log and "ru" in log


def test_gate_fails_on_a_missing_bundle(tmp_path: Path) -> None:
    code, log = _run(["--app", str(tmp_path / "Nope.app")])
    assert "not found" in log
    assert code == 2


def test_gate_refuses_ipa_members_escaping_the_destination(tmp_path: Path) -> None:
    ipa = tmp_path / "hostile.ipa"
    with zipfile.ZipFile(ipa, "w") as archive:
        archive.writestr("../escape.txt", "x")
        archive.writestr("Payload/Origa.app/Info.plist", plistlib.dumps({}))
    code, log = _run(["--ipa", str(ipa)])
    assert code == 2
    assert "../escape.txt" in log
    assert not (tmp_path.parent / "escape.txt").exists()


def _binarize_strings(root: Path) -> None:
    """Xcode's CopyStringsFile turns every `.strings` into a binary plist
    (`builtin-copyStrings --outputencoding binary`), as seen in the iOS job
    of run 52742320225."""
    for path in root.rglob("InfoPlist.strings"):
        text = path.read_text(encoding="utf-8")
        entries = dict(re.findall(r'^"([^"]+)"\s*=\s*"(.*)"\s*;', text, re.MULTILINE))
        path.write_bytes(plistlib.dumps(entries, fmt=plistlib.FMT_BINARY))


def _rezip_ipa(root: Path) -> Path:
    ipa = root / "Origa.ipa"
    with zipfile.ZipFile(ipa, "w") as archive:
        for path in sorted((root / "payload").rglob("*")):
            if path.is_file():
                archive.write(path, path.relative_to(root))
    return ipa


def test_gate_accepts_binary_strings_in_an_ipa(tmp_path: Path) -> None:
    _make_ipa(tmp_path)
    _binarize_strings(tmp_path / "payload")
    ipa = _rezip_ipa(tmp_path)
    code, log = _run(["--ipa", str(ipa)])
    assert code == 0, log


def test_gate_accepts_binary_strings_in_a_mac_app(tmp_path: Path) -> None:
    app = _make_mac_app(tmp_path)
    _binarize_strings(app)
    code, log = _run(["--app", str(app)])
    assert code == 0, log


def test_gate_still_names_a_missing_key_in_binary_strings(tmp_path: Path) -> None:
    ipa = _make_ipa(tmp_path)
    _binarize_strings(tmp_path / "payload")
    target = tmp_path / "payload" / "Origa.app" / "en.lproj" / "InfoPlist.strings"
    entries = plistlib.loads(target.read_bytes())
    del entries["NSCameraUsageDescription"]
    target.write_bytes(plistlib.dumps(entries, fmt=plistlib.FMT_BINARY))
    code, log = _run(["--ipa", str(_rezip_ipa(tmp_path))])
    assert code == 1, log
    assert "NSCameraUsageDescription is missing or empty" in log, log
