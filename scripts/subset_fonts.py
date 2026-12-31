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
"""

from __future__ import annotations

import hashlib
import re
import subprocess
import sys
import zipfile
from collections.abc import Iterable
from dataclasses import dataclass
from pathlib import Path
from _cdn_corpus import corpus_dir

PROJECT_ROOT = Path(__file__).resolve().parent.parent
CDN_DIR = corpus_dir()
FONTS_OUT = CDN_DIR / "fonts"
CACHE_DIR = PROJECT_ROOT / "scripts" / ".font_cache"
CDN_MANIFEST = PROJECT_ROOT / "end2end" / "cdn-manifest.txt"
UI_INDEX_HTML = PROJECT_ROOT / "origa_ui" / "index.html"

LATIN_UNICODES = "U+0000-007F,U+00A0-00FF,U+2000-206F,U+20A0-20CF,U+2100-214F"
# Cyrillic Supplement + Extended-A/B/C + Hryvnia sign. Cormorant Garamond and
# IBM Plex Mono ship these glyphs; subsetting them in keeps Cyrillic UI text
# from falling back to a system font (see ADR-030).
CYRILLIC_UNICODES = "U+0400-052F,U+1C80-1C88,U+20B4,U+2DE0-2DFF,U+A640-A69F"
# Latin-Extended (diacritics for Vietnamese/EA langs). Noto Sans is the UI
# body font and must render Vietnamese loanwords / IPA; IBM Plex Mono keeps
# the same ranges for the mono role (code, technical data).
LATIN_EXTENDED_UNICODES = "U+0100-017F,U+1E00-1EFF"
LATIN_CYRILLIC_UNICODES = (
    f"{LATIN_UNICODES},{LATIN_EXTENDED_UNICODES},{CYRILLIC_UNICODES}"
)
# Ranges included wholesale into the corpus (small, always needed).
WHOLESALE_RANGES: tuple[range, ...] = (
    range(0x3000, 0x3040),  # CJK symbols and punctuation
    range(0x3040, 0x3100),  # Hiragana + katakana
    range(0xFF00, 0xFFEF + 1),  # Halfwidth/Fullwidth forms
    range(0x0020, 0x007F),  # ASCII
    # Hangul Compatibility Jamo (ㅋㅋ, ㅡㅡ …). U+3130/U+313F/U+3140 are
    # unassigned in Unicode — no font carries them, so only assigned
    # subranges go in wholesale (the cmap invariant checks exact coverage).
    range(0x3131, 0x313E + 1),
    range(0x3141, 0x318E + 1),
)

# Hangul ranges collected into the corpus (used-syllable subsetting keeps the
# KR font small; the full U+AC00-D7AF block is ~11k glyphs).
HANGUL_RANGES: tuple[tuple[int, int], ...] = (
    (0x1100, 0x11FF + 1),  # Hangul Jamo
    (0x3131, 0x313E + 1),  # Hangul Compatibility Jamo (assigned)
    (0x3141, 0x318E + 1),  # Hangul Compatibility Jamo (assigned)
    (0xAC00, 0xD7A4),  # Hangul Syllables
)


def _is_hangul(codepoint: int) -> bool:
    return any(start <= codepoint < end for start, end in HANGUL_RANGES)


# Text outside cdn/ that the UI renders: the Korean locale and the KO/VI
# Locale sources scanned for hangul on top of the cdn/ content (the
# merged cdn/ data itself — vocab chunks, phrase translations, grammar
# overlay — now carries the bulk of the hangul corpus).
EXTRA_CORPUS_GLOBS: tuple[str, ...] = ("origa_ui/locales/ko.json",)
# Kanji ranges: only codepoints actually present in cdn/ content are kept,
# otherwise the full ~20k ideograph block would defeat subsetting.
KANJI_RANGES: tuple[tuple[int, int], ...] = (
    (0x2E80, 0x2FE0),  # CJK Radicals Supplement (kanji constructor tiles, uwuwu #3447)
    (0x2F00, 0x2FE0),  # Kangxi Radicals
    (0x31C0, 0x31E4),  # CJK Strokes (IDS stroke components)
    (0x3400, 0x4DC0),  # CJK Unified Ideographs Extension A
    (0x4E00, 0x9FFF + 1),  # CJK Unified Ideographs
    (0xF900, 0xFAFF + 1),  # CJK Compatibility Ideographs
)
# Ideographic description components outside these ranges (the SIP,
# U+20000+) are not in the JP subset by design: they fall through to the
# Origa Han Tiles faces in the CSS stacks (uwuwu #3447), and a record
# using a glyph none of the shipped faces carries is dropped by
# `build_kanji_ids.py` before it ships.


def _is_kanji(codepoint: int) -> bool:
    return any(start <= codepoint < end for start, end in KANJI_RANGES)


@dataclass(frozen=True)
class Source:
    logical: str
    url: str
    sha256: str
    kind: str  # "cjk" | "latin_static" | "latin_variable"
    archive: str | None = None
    extract_glob: str | None = None


SOURCES: tuple[Source, ...] = (
    Source(
        logical="noto-sans-jp-400",
        url="https://github.com/notofonts/noto-cjk/releases/download/Sans2.004/16_NotoSansJP.zip",
        sha256="2bbdd2c20f30670b39ca735c96d75f1fdabdb348103e43b820cf17701fd22b18",
        kind="cjk",
        archive="NotoSansJP.zip",
        extract_glob="NotoSansJP-Regular.otf",
    ),
    # Hangul companion to Noto Sans JP (same noto-cjk release, ADR-030
    # pattern): subsets to the hangul actually used by the KO locale and the
    # translation overlays. Subset via the shared corpus text file — the JP
    # font keeps kanji/kana, this one keeps hangul.
    Source(
        logical="noto-sans-kr-400",
        url="https://github.com/notofonts/noto-cjk/releases/download/Sans2.004/17_NotoSansKR.zip",
        sha256="ac7eeb4e2b0d41de8ff31b2d6e1e2a41caf253fd5cefb380bfa1f40f1747b612",
        kind="cjk",
        archive="NotoSansKR.zip",
        extract_glob="NotoSansKR-Regular.otf",
    ),
    # Kanji constructor tiles (uwuwu #3447): components the JP subset
    # cannot draw (SIP ideographs, CN-only forms) fall through to this
    # family in the CSS stacks. BabelStone Han (Arphic Public License),
    # subset to the IDS components and renamed — a modified font must not
    # ship under the upstream name (APL §2a). Pinned v18.0.2 release.
    Source(
        logical="origa-han-basic",
        url="https://github.com/babelstone/babelstonehan-ufo/releases/download/v18.0.2/BabelStoneHanBasic.ttf",
        sha256="c0f98be302082eaa937c91dba63765a4aca570151d5a5f07f8642c7540dd6efa",
        kind="cjk_tiles",
    ),
    Source(
        logical="origa-han-extra",
        url="https://github.com/babelstone/babelstonehan-ufo/releases/download/v18.0.2/BabelStoneHanExtra.ttf",
        sha256="1e863d75c0550cbce1a751334bb6a9509c304107349abf6523d0133c5d48b212",
        kind="cjk_tiles",
    ),
    Source(
        logical="cormorant-garamond",
        url="https://raw.githubusercontent.com/google/fonts/main/ofl/cormorantgaramond/CormorantGaramond%5Bwght%5D.ttf",
        sha256="b20b7d9626dd956b2c5e558692ad328b1f19e3275e2782db4fa07670d83f35e0",
        kind="latin_cyrillic_variable",
    ),
    Source(
        logical="cormorant-garamond-italic",
        url="https://raw.githubusercontent.com/google/fonts/main/ofl/cormorantgaramond/CormorantGaramond-Italic%5Bwght%5D.ttf",
        sha256="0f48ea6abb2084537854f7174c470991a463b13036309e3b50a81511611c530d",
        kind="latin_cyrillic_variable",
    ),
    # UI body font (uwuwu#2118): variable Noto Sans normal + italic. The
    # logical names are deliberately not prefixes of each other or of
    # noto-sans-jp-400 / noto-sans-kr-400 — the stale-file glob
    # `f"{logical}-*.woff2"` below must never match a sibling logical.
    Source(
        logical="noto-sans-latin",
        url="https://raw.githubusercontent.com/google/fonts/main/ofl/notosans/NotoSans%5Bwdth%2Cwght%5D.ttf",
        sha256="bfb7bb691513f12e734dc346c03a03f784912432d7e3fa8e56efcf906fe86b3d",
        kind="latin_cyrillic_vietnamese_variable",
    ),
    Source(
        logical="noto-sans-italic",
        url="https://raw.githubusercontent.com/google/fonts/main/ofl/notosans/NotoSans-Italic%5Bwdth%2Cwght%5D.ttf",
        sha256="58e6e0ebd1931b29a365aa2d3e2ee9a9e831a3af7cf3ad1462d4e72154f0b291",
        kind="latin_cyrillic_vietnamese_variable",
    ),
    Source(
        logical="ibm-plex-mono-300",
        url="https://raw.githubusercontent.com/google/fonts/main/ofl/ibmplexmono/IBMPlexMono-Light.ttf",
        sha256="780bcf65509d72a35ec114b57bcbe220dc6b77d8ea2e9b25e294be3c570c5025",
        kind="latin_cyrillic_vietnamese_static",
    ),
    Source(
        logical="ibm-plex-mono-400",
        url="https://raw.githubusercontent.com/google/fonts/main/ofl/ibmplexmono/IBMPlexMono-Regular.ttf",
        sha256="6a3412f058c7d8dfd9170c41e85ade48e5156ecb89356110ca57a0a27734af46",
        kind="latin_cyrillic_vietnamese_static",
    ),
    Source(
        logical="ibm-plex-mono-500",
        url="https://raw.githubusercontent.com/google/fonts/main/ofl/ibmplexmono/IBMPlexMono-Medium.ttf",
        sha256="a9b4c49bb299e05b5f6c481e7fb5e78943d2793249a0c8874ab574a2d1ea6755",
        kind="latin_cyrillic_vietnamese_static",
    ),
    Source(
        logical="ibm-plex-mono-400-italic",
        url="https://raw.githubusercontent.com/google/fonts/main/ofl/ibmplexmono/IBMPlexMono-Italic.ttf",
        sha256="3362fc791b0652193328b862c1c5f23a789bc7288b1617fa63302f88689a2a34",
        kind="latin_cyrillic_vietnamese_static",
    ),
)


def sha256_file(path: Path) -> str:
    hasher = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            hasher.update(chunk)
    return hasher.hexdigest()


def download(url: str, dest: Path) -> None:
    print(f"  downloading {url}")
    subprocess.run(
        ["curl", "-sSL", "--fail", "-o", str(dest), url],
        check=True,
    )


def ensure_source(src: Source) -> Path:
    """Return the local path to the extracted/ready-to-subset source font."""
    CACHE_DIR.mkdir(parents=True, exist_ok=True)
    if src.archive:
        archive_path = CACHE_DIR / src.archive
        if not archive_path.is_file() or sha256_file(archive_path) != src.sha256:
            download(src.url, archive_path)
        actual = sha256_file(archive_path)
        if actual != src.sha256:
            sys.exit(f"SHA256 mismatch for {src.archive}: {actual} != {src.sha256}")
        return extract_from_zip(archive_path, src.extract_glob or "*.otf")
    else:
        filename = src.url.rsplit("/", 1)[-1]
        font_path = CACHE_DIR / filename
        if not font_path.is_file() or sha256_file(font_path) != src.sha256:
            download(src.url, font_path)
        actual = sha256_file(font_path)
        if actual != src.sha256:
            sys.exit(f"SHA256 mismatch for {filename}: {actual} != {src.sha256}")
        return font_path


def extract_from_zip(archive_path: Path, pattern: str) -> Path:
    with zipfile.ZipFile(archive_path) as zf:
        matches = [n for n in zf.namelist() if Path(n).match(pattern)]
        if not matches:
            sys.exit(f"No file matching {pattern} in {archive_path.name}")
        target = CACHE_DIR / Path(matches[0]).name
        target.write_bytes(zf.read(matches[0]))
        return target


# Files whose kanji are reference data (radical -> every kanji sharing it),
# not text the UI renders; including them would bloat the subset to ~12k glyphs.
CORPUS_EXCLUDE: frozenset[str] = frozenset({"dictionary/radicals.json"})


def extract_cjk_corpus() -> set[int]:
    """Build the glyph set for Noto subsetting.

    Wholesale ranges (kana, punctuation, ASCII) are included in full since they
    are small and always relevant. Kanji are added only when actually present in
    the cdn/ content, so the subset stays bounded to the app's real vocabulary.
    Reference-only files (see CORPUS_EXCLUDE) are skipped.
    """
    corpus: set[int] = set()
    for r in WHOLESALE_RANGES:
        corpus.update(r)

    for json_path in CDN_DIR.rglob("*.json"):
        rel = json_path.relative_to(CDN_DIR).as_posix()
        if rel in CORPUS_EXCLUDE:
            continue
        try:
            text = json_path.read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            continue
        for ch in text:
            # Kanji feeds the JP subset; hangul now lives in the CDN data
            # itself (vocab chunks, phrase translations, grammar overlays)
            # and feeds the KR subset — collecting only from the locale and
            # the translation overlays would ship a tofu-prone font.
            if _is_kanji(ord(ch)) or _is_hangul(ord(ch)):
                corpus.add(ord(ch))

    for pattern in EXTRA_CORPUS_GLOBS:
        matches = sorted(PROJECT_ROOT.glob(pattern))
        if not matches:
            # These are pinned in-repo files: a missing match means the
            # locale/overlay was renamed and the hangul corpus would silently
            # shrink — fail loudly instead of shipping a tofu-prone subset.
            sys.exit(f"Hangul corpus glob matched nothing: {pattern}")
        for path in matches:
            try:
                text = path.read_text(encoding="utf-8")
            except (OSError, UnicodeDecodeError) as e:
                sys.exit(f"Failed to read hangul corpus source {path}: {e}")
            for ch in text:
                if _is_hangul(ord(ch)):
                    corpus.add(ord(ch))
    return corpus


def write_corpus_file(
    codepoints: Iterable[int], filename: str = "cjk_corpus.txt"
) -> Path:
    corpus_path = CACHE_DIR / filename
    chars = "".join(chr(c) for c in sorted(codepoints))
    corpus_path.write_text(chars, encoding="utf-8")
    return corpus_path


def unicode_for_kind(kind: str) -> str:
    """Pick the `--unicodes` range for a non-CJK source.

    Cormorant Garamond and IBM Plex Mono both ship Cyrillic (and IBM Plex Mono
    adds Latin-Extended for Vietnamese), so they share the Latin+Cyrillic range
    (see ADR-030). Plain Latin-only fonts would fall back to the base range.
    """
    if kind in ("latin_cyrillic_variable", "latin_cyrillic_vietnamese_static"):
        return LATIN_CYRILLIC_UNICODES
    if kind == "latin_cyrillic_vietnamese_variable":
        # Body font (uwuwu#2118): LATIN_CYRILLIC_UNICODES stops Latin-Extended
        # at U+017F, which drops the Vietnamese letters ơ/ư (U+01A0-01A1,
        # U+01AF-01B0, Latin Extended-B). The gwfh vietnamese range lists them
        # explicitly; mirror that here so the VI locale never falls back.
        return LATIN_CYRILLIC_UNICODES + ",U+01A0-01A1,U+01AF-01B0"
    return LATIN_UNICODES


def extract_tiles_corpus() -> set[int]:
    """Code points of every IDS component in `dictionary/kanji_ids.json`.

    The tiles font carries exactly these (plus nothing else): the JP
    subset misses SIP ideographs and CN-only forms, those fall through
    to it by CSS stack order.
    """
    components_path = CDN_DIR / "dictionary" / "kanji_ids_components.txt"
    if components_path.is_file():
        return {ord(ch) for ch in components_path.read_text(encoding="utf-8")}
    ids_path = CDN_DIR / "dictionary" / "kanji_ids.json"
    if not ids_path.is_file():
        return set()
    import json

    ids = json.loads(ids_path.read_text(encoding="utf-8"))["ids"]
    idc = set("⿰⿱⿲⿳⿴⿵⿶⿷⿸⿹⿺⿻")
    return {ord(ch) for seq in ids.values() for ch in seq if ch not in idc}


def rename_tiles_font(path: Path) -> None:
    """Rename a subset BabelStone face to the family the CSS stacks name.

    The Arphic Public License requires a modified distribution to carry a
    different font name; the subset is a modification.
    """
    from fontTools.ttLib import TTFont

    font = TTFont(path)
    names = {
        1: "Origa Han Tiles",
        2: "Regular",
        4: "Origa Han Tiles Regular",
        6: "OrigaHanTiles-Regular",
        16: "Origa Han Tiles",
        17: "Regular",
        25: "OrigaHanTiles-Regular",
    }
    for name_id, text in names.items():
        for platform_id, plat_enc, lang_id in ((3, 1, 0x409), (1, 0, 0), (0, 3, 0)):
            font["name"].setName(name_id, text, platform_id, plat_enc, lang_id)
    font.save(path)


def subset_one(
    src_path: Path, src: Source, corpus_path: Path, tiles_path: Path
) -> Path:
    """Run pyftsubset and return the path to the content-hashed output."""
    raw_out = FONTS_OUT / f"{src.logical}.raw.woff2"
    cmd = [sys.executable, "-m", "fontTools.subset", str(src_path)]
    if src.kind == "cjk":
        cmd += ["--text-file=" + str(corpus_path)]
    elif src.kind == "cjk_tiles":
        cmd += ["--text-file=" + str(tiles_path)]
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


def sync_preload_links(
    font_files: Iterable[str], index_html: Path = UI_INDEX_HTML
) -> list[str]:
    """Point index.html font links at the freshly produced woff2 names.

    The preload <link> in index.html carries a content-hash filename that no
    other tooling rewrites — the drift behind the font-404 incidents (June
    2026 CI, Nov 2026 prod). For each produced ``fonts/<logical>-<sha8>.woff2``,
    rewrite quoted-attribute references to the same logical name carrying a
    different hash. The match is anchored to quoted attribute values, so plain
    text mentions survive; the 8-hex constraint keeps sibling logical names
    intact (``cormorant-garamond`` never matches ``cormorant-garamond-italic-…``).

    Returns the rewritten filenames; empty when nothing changed.
    """
    if not index_html.is_file():
        sys.exit(f"Font link sync target is missing: {index_html}")
    html = index_html.read_text(encoding="utf-8")

    updated: list[str] = []
    for font_relative in font_files:
        final_name = Path(font_relative).name
        logical = final_name.rsplit("-", 1)[0]
        pattern = re.compile(
            rf'(?P<pre>"[^"]*/){re.escape(logical)}-[0-9a-f]{{8}}\.woff2(?P<post>")'
        )
        new_html = pattern.sub(rf"\g<pre>{final_name}\g<post>", html)
        if new_html != html:
            updated.append(final_name)
            html = new_html
    if updated:
        index_html.write_text(html, encoding="utf-8")
    return updated


def update_cdn_manifest(font_relative: Iterable[str]) -> None:
    start_marker = "# FONTS-START"
    end_marker = "# FONTS-END"
    original = (
        CDN_MANIFEST.read_text(encoding="utf-8").splitlines()
        if CDN_MANIFEST.is_file()
        else []
    )

    marker_count = sum(
        1 for line in original if line.strip() in (start_marker, end_marker)
    )
    if marker_count == 1:
        sys.exit(
            f"{CDN_MANIFEST} has a lone FONTS marker; remove the stray marker or "
            "pair START/END before regenerating."
        )

    outside: list[str] = []
    in_block = False
    for line in original:
        if line.strip() == start_marker:
            in_block = True
            continue
        if line.strip() == end_marker:
            in_block = False
            continue
        if not in_block:
            outside.append(line)

    block = [start_marker, *sorted(font_relative), end_marker]
    body = "\n".join(outside).rstrip()
    content = (
        body + "\n\n" + "\n".join(block) + "\n" if body else "\n".join(block) + "\n"
    )
    CDN_MANIFEST.write_text(content, encoding="utf-8")


def main() -> None:
    FONTS_OUT.mkdir(parents=True, exist_ok=True)

    corpus_path = write_corpus_file(extract_cjk_corpus())
    tiles_path = write_corpus_file(extract_tiles_corpus(), "tiles_corpus.txt")

    print("Subsetting fonts:")
    produced: list[str] = []
    for src in SOURCES:
        try:
            source_path = ensure_source(src)
        except (subprocess.CalledProcessError, OSError):
            # Transient network failure (e.g. release-assets.githubusercontent.com
            # blocked). Preserve any existing woff2 for this logical name so the
            # CDN/font registry stays consistent; the source can be re-fetched
            # later from a network with access.
            existing = sorted(FONTS_OUT.glob(f"{src.logical}-*.woff2"))
            if existing:
                print(
                    f"  SKIP {src.logical}: source unavailable, keeping {existing[0].name}"
                )
                produced.append(f"fonts/{existing[0].name}")
            else:
                print(f"  SKIP {src.logical}: source unavailable and no existing woff2")
            continue
        # Remove only the stale woff2 for this logical before regenerating.
        for stale in FONTS_OUT.glob(f"{src.logical}-*.woff2"):
            stale.unlink()
        raw = subset_one(source_path, src, corpus_path, tiles_path)
        if src.kind == "cjk_tiles":
            rename_tiles_font(raw)
        final = hash_rename(raw)
        size_kb = final.stat().st_size // 1024
        print(f"  {final.name}  ({size_kb} KB)")
        produced.append(f"fonts/{final.name}")

    update_cdn_manifest(produced)
    synced = sync_preload_links(produced)
    if synced:
        print(f"index.html font links updated: {', '.join(synced)}")
    verify_glyph_coverage()
    print(f"\nDone: {len(produced)} fonts in {FONTS_OUT}")
    print(f"Corpus: {len(corpus_path.read_text(encoding='utf-8'))} glyphs")


# Glyphs the font set MUST render: the bug-report kanji (must use Japanese
# forms), representative kana, and CJK punctuation. A failed assertion means
# the corpus scan or subset dropped coverage the app depends on.
MUST_HAVE = "食海語難挨拶あア。、「」ー"
# Cyrillic glyphs the UI body font MUST render now that Cormorant + IBM Plex
# Mono subsets include Cyrillic (ADR-030); Noto Sans (body font since
# uwuwu#2118) is checked against the same alphabet below. A failed assertion
# means the subset unicode range regressed and Cyrillic UI text would fall
# back to a system font.
CYRILLIC_MUST_HAVE = (
    "АаБбВвГгДдЕеЁёЖжЗзИиЙйКкЛлМмНнОоПпРрСсТтУуФфХхЦцЧчШшЩщЪъЫыЬьЭэЮюЯя"
)
# Vietnamese diacritics the body font MUST render (VI locale). The class
# "body font lacks glyphs for a locale" is closed fail-loud at generation,
# not by a runtime fallback. The sample spans precomposed vowels across the
# U+1EA0 block plus Latin-Extended letters.
VIET_MUST_HAVE = "ăâđêôơưếạọ"


def _require_glyphs(face: Path, required: str, label: str) -> None:
    """Fail loud when one generated face lacks any of `required` glyphs."""
    from fontTools.ttLib import TTFont

    cmap = TTFont(face).getBestCmap()
    missing = [c for c in required if ord(c) not in cmap]
    if missing:
        sys.exit(f"{label}: {missing} missing from {face.name}")


def verify_glyph_coverage() -> None:
    from fontTools.ttLib import TTFont

    noto = next(FONTS_OUT.glob("noto-sans-jp-400-*.woff2"))
    _require_glyphs(noto, MUST_HAVE, "Coverage regression")
    print(f"Coverage OK: {len(MUST_HAVE)} must-have glyphs present in {noto.name}")

    # Body-font invariant (uwuwu#2118): BOTH generated Noto Sans faces —
    # normal and italic — must carry the full RU alphabet and the VI
    # diacritic sample. Cycle over every file of each logical, not next():
    # a single-file check would silently pass with the italic face broken.
    for logical in ("noto-sans-latin", "noto-sans-italic"):
        files = sorted(FONTS_OUT.glob(f"{logical}-*.woff2"))
        if not files:
            sys.exit(f"Coverage regression: no generated file for {logical}")
        for face in files:
            _require_glyphs(face, CYRILLIC_MUST_HAVE, "Cyrillic coverage regression")
            _require_glyphs(face, VIET_MUST_HAVE, "Vietnamese coverage regression")
            print(
                f"Cyrillic+Vietnamese coverage OK in {face.name} "
                f"({len(CYRILLIC_MUST_HAVE)} + {len(VIET_MUST_HAVE)} glyphs)"
            )

    mono = next(FONTS_OUT.glob("ibm-plex-mono-400-*.woff2"))
    _require_glyphs(mono, CYRILLIC_MUST_HAVE, "Cyrillic coverage regression")
    print(
        f"Cyrillic coverage OK: {len(CYRILLIC_MUST_HAVE)} must-have glyphs present in {mono.name}"
    )

    # Hangul invariant: every hangul char the UI/overlays actually use must be
    # in the KR subset's cmap. The corpus is derived from the same sources, so
    # a failure here means the subset was generated against stale corpus data
    # (e.g. new KO strings landed but the font was not regenerated).
    kr = next(FONTS_OUT.glob("noto-sans-kr-400-*.woff2"))
    kr_cmap = TTFont(kr).getBestCmap()
    used_hangul = {
        cp
        for cp in extract_cjk_corpus()
        if any(start <= cp < end for start, end in HANGUL_RANGES)
    }
    hangul_missing = [chr(cp) for cp in sorted(used_hangul) if cp not in kr_cmap]
    if hangul_missing:
        sample = "".join(hangul_missing[:40])
        sys.exit(
            f"Hangul coverage regression: {len(hangul_missing)} used glyphs missing "
            f"from {kr.name} (sample: {sample}); regenerate fonts after KO text changes"
        )
    print(f"Hangul coverage OK: {len(used_hangul)} used glyphs present in {kr.name}")

    # Constructor tiles (uwuwu #3447): every component of the written IDS
    # records must render in the JP face or the tiles face — the constructor
    # shows them as tiles, a missing glyph is an empty square the learner
    # cannot tell apart from its neighbours.
    ids_path = CDN_DIR / "dictionary" / "kanji_ids.json"
    if ids_path.is_file():
        import json

        ids = json.loads(ids_path.read_text(encoding="utf-8"))["ids"]
        idc = set("⿰⿱⿲⿳⿴⿵⿶⿷⿸⿹⿺⿻")
        needed = sorted(
            {ord(ch) for seq in ids.values() for ch in seq if ch not in idc}
        )
        covered: set[int] = set(TTFont(noto).getBestCmap())
        for face_pattern in ("origa-han-basic-*.woff2", "origa-han-extra-*.woff2"):
            for face_path in sorted(FONTS_OUT.glob(face_pattern)):
                covered |= set(TTFont(face_path).getBestCmap())
        missing = [chr(cp) for cp in needed if cp not in covered]
        if missing:
            sys.exit(
                "IDS tile coverage regression: "
                f"{len(missing)} components missing from JP+tiles faces "
                f"(sample: {''.join(missing[:40])})"
            )


if __name__ == "__main__":
    main()
