#!/usr/bin/env python3
"""Gate: the Apple bundle declares the Origa locales (uwuwu #3239).

The App Store builds its "Languages" field from the localizations a bundle
declares, and iOS and macOS pick the system permission prompt text from
`<lang>.lproj/InfoPlist.strings`. The bundle is complete when:

- `Info.plist` carries `CFBundleLocalizations` with every expected locale;
- `<lang>.lproj/InfoPlist.strings` exists for every expected locale inside the
  bundle (`Contents/Resources` on macOS, the bundle root on iOS);
- every strings file names every usage-description key of the carrier
  (`KEYS` per platform: microphone and speech on macOS, plus camera and photo
  library on iOS; a bundle with a `Contents` folder counts as macOS).

Usage inside `_build-tauri-apple.yml`:

    python3 .github/scripts/check_bundle_localizations.py --app "$APP_PATH"
    python3 .github/scripts/check_bundle_localizations.py --ipa "$IPA_PATH"

`--ipa` unpacks the archive into a temporary directory and checks the single
`Payload/*.app` inside. Exit codes: 0 complete, 1 an incomplete bundle (every
missing locale and key is listed in one run), 2 the bundle was not found.
Standard library only.
"""

from __future__ import annotations

import argparse
import plistlib
import re
import sys
import tempfile
import zipfile
from pathlib import Path
from typing import TextIO

LOCALES = ("en", "ru", "ko", "vi")
MACOS_KEYS = ("NSMicrophoneUsageDescription", "NSSpeechRecognitionUsageDescription")
IOS_KEYS = MACOS_KEYS + ("NSCameraUsageDescription", "NSPhotoLibraryUsageDescription")
_ENTRY_RE = re.compile(r'^"([^"]+)"\s*=\s*"(.*)"\s*;', re.MULTILINE)


def _read_strings(path: Path) -> dict[str, str]:
    raw = path.read_bytes()
    # Xcode's CopyStringsFile rewrites every `.strings` into a binary
    # plist (`builtin-copyStrings --outputencoding binary`), so that is
    # what a built bundle carries; the text form is only the source file.
    if raw.startswith(b"bplist"):
        entries = plistlib.loads(raw)
        if isinstance(entries, dict):
            return {str(key): str(value) for key, value in entries.items()}
        return {}
    for encoding in ("utf-8-sig", "utf-16"):
        try:
            text = raw.decode(encoding)
        except UnicodeDecodeError:
            continue
        return dict(_ENTRY_RE.findall(text))
    return {}


def _find_strings(bundle: Path, lang: str) -> Path | None:
    candidates = (
        bundle / f"{lang}.lproj" / "InfoPlist.strings",
        bundle / "Contents" / "Resources" / f"{lang}.lproj" / "InfoPlist.strings",
    )
    return next((path for path in candidates if path.is_file()), None)


def _check_app(bundle: Path, out: TextIO) -> int:
    problems: list[str] = []

    info_path = next(
        (
            p
            for p in (bundle / "Info.plist", bundle / "Contents" / "Info.plist")
            if p.is_file()
        ),
        bundle / "Info.plist",
    )
    if not info_path.is_file():
        print(f"error: no Info.plist in {bundle}", file=out)
        return 1
    with info_path.open("rb") as fh:
        info = plistlib.load(fh)
    declared = info.get("CFBundleLocalizations", [])
    if not declared:
        problems.append(f"{info_path}: CFBundleLocalizations is missing")
    else:
        missing = [lang for lang in LOCALES if lang not in declared]
        for lang in missing:
            problems.append(f"{info_path}: CFBundleLocalizations: {lang} is missing")

    keys = MACOS_KEYS if (bundle / "Contents").is_dir() else IOS_KEYS
    for lang in LOCALES:
        strings = _find_strings(bundle, lang)
        if strings is None:
            problems.append(f"{bundle}: {lang}.lproj/InfoPlist.strings is missing")
            continue
        entries = _read_strings(strings)
        for key in keys:
            if not entries.get(key, "").strip():
                problems.append(f"{strings}: {key} is missing or empty")

    print(
        f"bundle localizations of {bundle.name}: {'OK' if not problems else 'INCOMPLETE'}",
        file=out,
    )
    for problem in problems:
        print(f"  - {problem}", file=out)
    return 1 if problems else 0


def _find_single_app(root: Path, out: TextIO) -> Path | None:
    apps = sorted(
        path
        for path in root.rglob("*.app")
        if path.is_dir() and (path / "Info.plist").is_file()
    )
    if len(apps) != 1:
        print(
            f"error: expected one .app with Info.plist under {root}, found {len(apps)}",
            file=out,
        )
        return None
    return apps[0]


def _escaping_members(archive: zipfile.ZipFile) -> list[str]:
    # zip-slip guard: a member with an absolute path or a `..` component
    # would land outside the temp directory on extractall. The input here is
    # the workflow's own artifact, but the gate must stay safe on any .ipa.
    return [
        name
        for name in archive.namelist()
        if Path(name).is_absolute() or ".." in Path(name).parts
    ]


def check_ipa(ipa_path: Path, out: TextIO) -> int:
    if not zipfile.is_zipfile(ipa_path):
        print(f"error: {ipa_path} is not a zip archive", file=out)
        return 2
    with tempfile.TemporaryDirectory(prefix="origa-ipa-") as tmp:
        with zipfile.ZipFile(ipa_path) as archive:
            escaping = _escaping_members(archive)
            if escaping:
                for name in escaping:
                    print(
                        f"error: archive member escapes the destination: {name}",
                        file=out,
                    )
                return 2
            archive.extractall(tmp)
        app = _find_single_app(Path(tmp), out)
        if app is None:
            return 2
        return _check_app(app, out)


def main(argv: list[str] | None = None, stream: TextIO | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--app", type=Path, help="path to the built .app bundle")
    source.add_argument("--ipa", type=Path, help="path to the exported .ipa archive")
    args = parser.parse_args(argv)
    out = stream if stream is not None else sys.stdout

    if args.ipa is not None:
        if not args.ipa.is_file():
            print(f"error: {args.ipa} not found", file=out)
            return 2
        return check_ipa(args.ipa, out)

    app = args.app
    if not app.is_dir():
        print(f"error: {app} not found", file=out)
        return 2
    return _check_app(app, out)


if __name__ == "__main__":
    sys.exit(main())
