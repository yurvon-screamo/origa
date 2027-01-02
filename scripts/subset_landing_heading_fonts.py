"""Generate the light (300) Noto Sans JP / KR faces of the landing.

The JA and KO headings of the landing are set at weight 300, like the Cormorant
headings of the other locales, but only weight 400 of Noto Sans JP / KR was
self-hosted, so those headings rendered heavier than everywhere else
(uwuwu#3454). This script derives the 300 faces from the same pinned noto-cjk
archives the app generator uses (``font_sources.SOURCES``) and subsets them to
the glyph set of the landing's own 400 file of the same family: the light face
covers exactly what the regular one covers.

Run with fonttools available (woff2 flavor needs brotli):

    uv run --with "fonttools[woff]" scripts/subset_landing_heading_fonts.py

Output (content-hashed names, the hash is the cache-bust):

  - origa_landing/public/fonts/landing/noto-sans-{jp,kr}-300-<sha8>.woff2

After a run, point the ``@font-face`` URLs in
``origa_landing/style/input.css`` at the new names and update ``LICENSE.txt``
there if the source version changed.
"""

from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path
from shutil import move

from fontTools.ttLib import TTFont

from font_sources import SOURCES, Source, ensure_source, sha256_file

PROJECT_ROOT = Path(__file__).resolve().parent.parent
LANDING_FONTS = PROJECT_ROOT / "origa_landing" / "public" / "fonts" / "landing"

# (logical family, zip member with the light cut of the same release)
LIGHT_FACES: tuple[tuple[str, str], ...] = (
    ("noto-sans-jp", "NotoSansJP-Light.otf"),
    ("noto-sans-kr", "NotoSansKR-Light.otf"),
)


def _source(logical: str, extract_glob: str) -> Source:
    base = next(s for s in SOURCES if s.logical == logical)
    return Source(
        logical=base.logical,
        url=base.url,
        sha256=base.sha256,
        kind=base.kind,
        archive=base.archive,
        extract_glob=extract_glob,
    )


def subset_light(logical: str, extract_glob: str) -> Path:
    """Write ``<logical>-300-<sha8>.woff2`` and return its path."""
    regular = sorted(LANDING_FONTS.glob(f"{logical}-400-*.woff2"))
    if len(regular) != 1:
        sys.exit(f"{logical}: expected exactly one 400 file, found {len(regular)}")
    cmap = TTFont(regular[0]).getBestCmap()

    source = _source(f"{logical}-400", extract_glob)
    src_path = ensure_source(source)

    # The work file lives in a scratch directory: a failed subset leaves no
    # half-written face among the served fonts.
    with tempfile.TemporaryDirectory(prefix="landing-fonts-") as scratch:
        scratch = Path(scratch)
        glyphs_file = scratch / "glyphs.txt"
        glyphs_file.write_text(
            "".join(chr(cp) for cp in sorted(cmap)), encoding="utf-8"
        )
        raw_out = scratch / f"{logical}-300.raw.woff2"
        subprocess.run(
            [
                sys.executable,
                "-m",
                "fontTools.subset",
                str(src_path),
                "--text-file=" + str(glyphs_file),
                "--flavor=woff2",
                "--layout-features=*",
                "--output-file=" + str(raw_out),
            ],
            check=True,
        )

        digest = sha256_file(raw_out)[:8]
        final = LANDING_FONTS / f"{logical}-300-{digest}.woff2"
        move(raw_out, final)  # scratch and fonts may sit on different mounts
    for stale in LANDING_FONTS.glob(f"{logical}-300-*.woff2"):
        if stale != final:
            stale.unlink()
    return final


def main() -> None:
    for logical, extract_glob in LIGHT_FACES:
        out = subset_light(logical, extract_glob)
        glyphs = len(TTFont(out).getBestCmap())
        print(f"{out.name}: {out.stat().st_size} bytes, {glyphs} code points")


if __name__ == "__main__":
    main()
