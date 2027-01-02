"""The Tanaka examples.utf file: fetch, parse, clean.

A-lines carry the sentence and its English; B-lines carry the
tokenised headword index. _iter_examples yields (sid, sentence,
B-line) staying aligned with the sequential id even when a B-line is
skipped. Sentence gates live here with the file format.
"""

from __future__ import annotations

import re
import urllib.request
from collections.abc import Iterator
from pathlib import Path

EXAMPLES_URL = "https://www.edrdg.org/pub/Nihongo/examples.utf.gz"
MAX_SENT_CHARS = 60  # textbook register: short, self-contained
MIN_SENT_CHARS = 6
SENT_END = ("。", "？", "！", "！?", "？？")

# [M]/[F] gender tags and #ID= suffixes in Tanaka English translations
RE_GENDER_TAG = re.compile(r"\s*\[[MF]\]")
RE_ID_TAG = re.compile(r"#ID=\S+$")
RE_TRAIL_WS = re.compile(r"\s+")


def clean_en(en: str) -> str:
    en = RE_ID_TAG.sub("", en)
    en = RE_GENDER_TAG.sub("", en)
    return RE_TRAIL_WS.sub(" ", en).strip()


def ensure_examples_file(path: Path, work_dir: Path) -> None:
    """Fetch the corpus into `path.parent` unless a fresh copy exists."""
    if path.exists() and path.stat().st_size > 1_000_000:
        return
    import gzip

    gz = work_dir / "examples.utf.gz"
    if not gz.exists():
        print(f"downloading {EXAMPLES_URL} ...", flush=True)
        req = urllib.request.Request(
            EXAMPLES_URL, headers={"User-Agent": "origa-build"}
        )
        with urllib.request.urlopen(req, timeout=60) as resp, gz.open("wb") as dst:
            while chunk := resp.read(1 << 20):
                dst.write(chunk)
    with (
        gzip.open(gz, "rt", encoding="utf-8") as src,
        path.open("w", encoding="utf-8") as dst,
    ):
        while chunk := src.read(1 << 20):
            dst.write(chunk)


def _iter_examples(path: Path) -> Iterator[tuple[int, dict, str | None]]:
    """Yield (sid, sentence, B-line) for every valid Tanaka A-line.

    A-line without a following B-line yields with None: sentences[sid] must
    stay aligned with the sequential id even if a corpus dump skips a B-line.
    """
    sid = 0
    pending: tuple[int, dict] | None = None
    with path.open(encoding="utf-8") as fh:
        for raw in fh:
            if raw.startswith("A: "):
                if pending is not None:
                    yield pending[0], pending[1], None
                    pending = None
                a_part, _, en_part = raw[3:].partition("\t")
                ja = a_part.strip()
                ok = MIN_SENT_CHARS <= len(ja) <= MAX_SENT_CHARS and ja.endswith(
                    SENT_END
                )
                if ok:
                    sentence = {
                        "id": sid,
                        "x": ja,
                        "en": clean_en(en_part.strip()),
                        "f": [],
                    }
                    pending = (sid, sentence)
                    sid += 1
                continue
            if raw.startswith("B: ") and pending is not None:
                yield pending[0], pending[1], raw[3:]
                pending = None
    if pending is not None:
        yield pending[0], pending[1], None
