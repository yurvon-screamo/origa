"""Pinned source fonts: registry, download cache, archive extraction.

Every source is pinned by URL + SHA256; a mismatch aborts, so an upstream
change forces a deliberate hash update (reproducibility, NFR-4). Archives
are unpacked into the shared cache the landing heading script also uses.
"""

from __future__ import annotations

import hashlib
import subprocess
import sys
import zipfile
from dataclasses import dataclass
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parent.parent
CACHE_DIR = PROJECT_ROOT / "scripts" / ".font_cache"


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
