"""Kanji art shipped with the corpus: plausibility and the art manifest.

A per-kanji SVG must be a plausible drawing before it is uploaded (the
client refuses implausible art), and kanji_art_manifest.json lists the
kanji that have art so clients stop probing for missing files.
"""

from __future__ import annotations

from pathlib import Path
import json
import sys

from _cdn_deploy_scope import _path_in_scope


def svg_body_plausible(svg_path: Path) -> bool:
    """True when the SVG body starts with ``<svg`` after BOM/whitespace —
    the client-side ``is_plausible_svg`` invariant (see
    :func:`assert_kanji_art_plausible`)."""
    head = svg_path.read_bytes()[:32]
    head = head.lstrip().lstrip(b"\xef\xbb\xbf").lstrip()
    return head.startswith(b"<svg")


def assert_selected_kanji_art_plausible(cdn_dir: Path, selection: list[str]) -> None:
    """Targeted-mode plausibility gate (uwuwu #2509): every selected local
    SVG under the kanji art dirs must satisfy :func:`svg_body_plausible`
    before any remote listing or upload. Selected SVGs ship under the
    immutable header, so an implausible body would be rejected by every
    client forever — the same chain the full-deploy assert guards."""
    for folder in ("kanji_animations", "kanji_frames"):
        dir_path = cdn_dir / folder
        if not dir_path.is_dir():
            continue
        for svg_path in sorted(dir_path.glob("*.svg")):
            key = svg_path.relative_to(cdn_dir).as_posix()
            if not _path_in_scope(key, selection):
                continue
            if not svg_body_plausible(svg_path):
                print(
                    f"ERROR: {svg_path}: implausible kanji art body "
                    "(must start with '<svg'; see is_plausible_svg)",
                    file=sys.stderr,
                )
                sys.exit(1)


def assert_kanji_art_plausible(cdn_dir: Path) -> None:
    """Fail the deploy when a kanji art SVG has an implausible body.

    The client-side self-heal (``origa_ui ... kanji_art_manifest.rs::
    is_plausible_svg``) treats any 200 body that does not start with
    ``<svg`` as a poisoned cache entry and purges it. A regenerated art
    file with an XML prolog (or BOM+prolog) would therefore be rejected
    by every client forever. Asserting the invariant here — at deploy
    time, before anything is uploaded — turns that silent client-side
    breakage into a loud deploy failure.
    """
    checked = 0
    for folder in ("kanji_animations", "kanji_frames"):
        dir_path = cdn_dir / folder
        if not dir_path.is_dir():
            continue
        for svg_path in sorted(dir_path.glob("*.svg")):
            checked += 1
            if not svg_body_plausible(svg_path):
                print(
                    f"ERROR: {svg_path}: implausible kanji art body "
                    "(must start with '<svg'; see is_plausible_svg)",
                    file=sys.stderr,
                )
                sys.exit(1)
    if checked:
        print(f"  kanji art bodies plausible ({checked} files, <svg prolog invariant)")


def generate_kanji_art_manifest(cdn_dir: Path) -> None:
    """Write kanji_art_manifest.json (#540): the kanji that actually have
    per-file SVG art on the CDN, per kind. Clients filter their download
    lists (card pre-cache) and runtime fallbacks against it instead of
    discovering missing files through 404 storms.

    Sorted lists keep the file byte-deterministic; the file is deployed
    from the repo root (NOT inside kanji_frames/) so the directory-wide
    immutable cache rule never applies to it (release-updated default).
    """
    manifest: dict[str, list[str]] = {}
    for key, folder in (("frames", "kanji_frames"), ("animations", "kanji_animations")):
        dir_path = cdn_dir / folder
        kanji = sorted(p.stem for p in dir_path.glob("*.svg") if len(p.stem) == 1)
        manifest[key] = kanji
        print(f"  kanji_art_manifest {key}: {len(kanji)} kanji")
    out_path = cdn_dir / "kanji_art_manifest.json"
    out_path.write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
