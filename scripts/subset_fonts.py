"""Generate self-hosted subset woff2 fonts for origa_ui.

Downloads pinned source fonts, extracts the CJK glyph corpus from the cdn/
content, subsets each font to the glyphs the app actually uses, and writes
content-hash-versioned woff2 files to cdn/fonts/. Hashing the filename gives
automatic CDN cache-bust on regeneration (PR #182 edge-poisoning class).

Run with fonttools available (woff2 flavor needs brotli):

    uv run --with "fonttools[woff]" scripts/subset_fonts.py

Outputs:
  - cdn/fonts/<logical>-<sha8>.woff2   (10 files)
  - end2end/cdn-manifest.txt            (FONTS-START/END block refreshed)

Source fonts are pinned by URL + SHA256; a mismatch aborts the run so an
upstream change forces a deliberate hash update (reproducibility, NFR-4).

Sources live in font_sources, the glyph corpus in font_glyph_corpus,
output sync in font_subset_manifest, coverage invariants in
font_coverage_check; this entry subsets and orchestrates.
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

from _cdn_corpus import corpus_dir
from font_coverage_check import verify_glyph_coverage
from font_glyph_corpus import extract_cjk_corpus, write_corpus_file
from font_sources import SOURCES, Source, ensure_source, sha256_file
from font_subset_manifest import (
    sync_preload_links,
    unicode_for_kind,
    update_cdn_manifest,
)

CDN_DIR = corpus_dir()
FONTS_OUT = CDN_DIR / "fonts"


def subset_one(src_path: Path, src: Source, corpus_path: Path) -> Path:
    """Run pyftsubset and return the path to the content-hashed output."""
    raw_out = FONTS_OUT / f"{src.logical}.raw.woff2"
    cmd = [sys.executable, "-m", "fontTools.subset", str(src_path)]
    if src.kind == "cjk":
        cmd += ["--text-file=" + str(corpus_path)]
    else:
        cmd += ["--unicodes=" + unicode_for_kind(src.kind)]
    cmd += [
        "--flavor=woff2",
        "--layout-features=*",
        "--output-file=" + str(raw_out),
    ]
    subprocess.run(cmd, check=True)
    return raw_out


def hash_rename(raw_path: Path) -> Path:
    digest = sha256_file(raw_path)[:8]
    final = raw_path.with_name(
        f"{raw_path.name.removesuffix('.raw.woff2')}-{digest}.woff2"
    )
    raw_path.replace(final)
    return final


def produce_font(src: Source, corpus_path: Path) -> str:
    """Subset one source; returns its fonts/<name> path, or "" when skipped.

    A transient download failure keeps any existing woff2 for the
    logical name so the CDN/font registry stays consistent; the source
    can be re-fetched later from a network with access.
    """
    try:
        source_path = ensure_source(src)
    except (subprocess.CalledProcessError, OSError):
        # Transient network failure (e.g. release-assets.githubusercontent.com
        # blocked). Preserve any existing woff2 for this logical name.
        existing = sorted(FONTS_OUT.glob(f"{src.logical}-*.woff2"))
        if existing:
            print(
                f"  SKIP {src.logical}: source unavailable, keeping {existing[0].name}"
            )
            return f"fonts/{existing[0].name}"
        print(f"  SKIP {src.logical}: source unavailable and no existing woff2")
        return ""
    # Remove only the stale woff2 for this logical before regenerating.
    for stale in FONTS_OUT.glob(f"{src.logical}-*.woff2"):
        stale.unlink()
    raw = subset_one(source_path, src, corpus_path)
    final = hash_rename(raw)
    size_kb = final.stat().st_size // 1024
    print(f"  {final.name}  ({size_kb} KB)")
    return f"fonts/{final.name}"


def main() -> None:
    FONTS_OUT.mkdir(parents=True, exist_ok=True)

    corpus = extract_cjk_corpus()
    corpus_path = write_corpus_file(corpus)

    print("Subsetting fonts:")
    produced = [rel for src in SOURCES if (rel := produce_font(src, corpus_path))]

    update_cdn_manifest(produced)
    synced = sync_preload_links(produced)
    if synced:
        print(f"index.html font links updated: {', '.join(synced)}")
    verify_glyph_coverage(FONTS_OUT, corpus)
    print(f"\nDone: {len(produced)} fonts in {FONTS_OUT}")
    print(f"Corpus: {len(corpus)} glyphs")


if __name__ == "__main__":
    main()
