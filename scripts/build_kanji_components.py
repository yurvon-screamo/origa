"""Build ``dictionary/kanji_components.json``: kanji → stroke tiles.

Source: KanjiVG release r20250816 (``kanjivg-20250816.xml.gz``), CC BY-SA 3.0,
<https://kanjivg.tagaini.net/>. The release data is never edited by hand: this
script is the only writer, it refuses a file whose sha256 differs from the pin,
and it copies stroke paths and positions verbatim.

A tile is a subtree of the kanji's KanjiVG group tree (rule R2, uwuwu #3481):

1. Tiles start as the direct children of the root. Strokes the root holds
   itself (its direct ``path`` children) belong to no component: they are
   kept apart as the kanji's ``rest``, so that tiles plus ``rest`` are every
   stroke of the glyph. Measured on the corpus of 2135: 114 kanji carry such
   strokes, 47 of them in the 27 kanji that have a constructor (五 loses
   two of its four strokes to ``rest``).
2. A child is cut into its own direct children (one level, no recursion) when
   its ``element`` is one character absent from the corpus and every direct
   child's ``element`` is one character present in the corpus.
3. Otherwise the child stays one tile, unnamed groups included.

``elements`` carries the metadata of the former ``radicals.json`` (stroke count,
JLPT, localized names). It comes from ``radicals.json`` on the first run and
from the previous ``kanji_components.json`` on every later one.

The file is machine-local corpus state (see ``_cdn_corpus``). Deploy it with
``deploy_cdn.py``; clients read the blob ``dictionary/kanji_components.rkyv``
built by ``cargo run -p utils -- build-cdn-rkyv``.

Usage::

    python scripts/build_kanji_components.py                # download the pinned release, build
    python scripts/build_kanji_components.py --xml-gz FILE  # read a local copy of the release
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import json
import re
import sys
import urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _cdn_corpus import corpus_dir  # noqa: E402

REL_PATH = Path("dictionary") / "kanji_components.json"
RADICALS_PATH = Path("dictionary") / "radicals.json"
KANJIVG_RELEASE = "r20250816"
KANJIVG_FILE = "kanjivg-20250816.xml.gz"
KANJIVG_SHA256 = "b36579789775ea912d5e98356bf243f54fb953fa3b58a16c2d6995f252e2a3e2"
KANJIVG_URL = f"https://github.com/KanjiVG/kanjivg/releases/download/{KANJIVG_RELEASE}/{KANJIVG_FILE}"
KANJIVG_NS = "{http://kanjivg.tagaini.net}"
SOURCE = f"KanjiVG {KANJIVG_RELEASE} ({KANJIVG_FILE}), CC BY-SA 3.0"
CANVAS = 109.0
METADATA_FIELDS = (
    "strokeCount",
    "jlpt",
    "name",
    "name_en",
    "description",
    "description_en",
    "name_ko",
    "description_ko",
    "name_vi",
    "description_vi",
)


def corpus_kanji(cdn_dir: Path) -> list[str]:
    """Kanji of the corpus ``kanji.json``, in file order."""
    data = json.loads(
        (cdn_dir / "dictionary" / "kanji.json").read_text(encoding="utf-8")
    )
    return [entry["kanji"] for entry in data["kanji"]]


def release_bytes(xml_gz: Path | None) -> bytes:
    """The decompressed KanjiVG release, pinned by sha256 of the gzip file."""
    raw = xml_gz.read_bytes() if xml_gz else urllib.request.urlopen(KANJIVG_URL).read()
    seen = hashlib.sha256(raw).hexdigest()
    if seen != KANJIVG_SHA256:
        raise SystemExit(
            f"KanjiVG release sha256 {seen} differs from the pin {KANJIVG_SHA256}"
        )
    return gzip.decompress(raw)


def kanji_roots(xml: bytes) -> dict[str, ET.Element]:
    """Root groups by character, keyed ``%05x`` like the ``id`` attribute.

    A ``kanji`` entry holds one root ``g``; its strokes and groups hang below it.
    """
    root = ET.fromstring(xml)
    return {
        kanji.get("id", "").replace("kvg:kanji_", ""): kanji.find("g")
        for kanji in root.iter("kanji")
    }


def groups(node: ET.Element) -> list[ET.Element]:
    return [child for child in node if child.tag == "g"]


def in_corpus(element: str | None, corpus: set[str]) -> bool:
    return element is not None and len(element) == 1 and element in corpus


def cut(root: ET.Element, corpus: set[str]) -> list[ET.Element]:
    """Tiles of one kanji root by rule R2."""
    tiles: list[ET.Element] = []
    for child in groups(root):
        kids = groups(child)
        splittable = kids and not in_corpus(child.get(KANJIVG_NS + "element"), corpus)
        if splittable and all(
            in_corpus(kid.get(KANJIVG_NS + "element"), corpus) for kid in kids
        ):
            tiles.extend(kids)
        else:
            tiles.append(child)
    return tiles


def _numbers(d: str) -> list[float]:
    """Numeric arguments of one SVG command chunk, signs included."""
    return [float(n) for n in re.findall(r"-?\d*\.?\d+(?:[eE]-?\d+)?", d)]


def path_points(d: str) -> list[tuple[float, float]]:
    """Vertices and curve controls of one stroke ``d``: M, L, C, S, Q, H, V, Z.

    A point of a curve (control or end) bounds the curve no worse than its
    polygon: a cubic stays inside the convex hull of its four points.
    """
    points: list[tuple[float, float]] = []
    tokens: list[tuple[str, list[float]]] = []
    current = ""
    buf = ""
    for ch in d:
        if ch.isalpha():
            if current:
                tokens.append((current, _numbers(buf)))
            current, buf = ch, ""
        else:
            buf += ch
    if current:
        tokens.append((current, _numbers(buf)))
    step_of = {"M": 2, "L": 2, "H": 1, "V": 1, "C": 6, "S": 4, "Q": 4}
    x = y = 0.0
    for command, args in tokens:
        upper = command.upper()
        if upper == "Z":
            points.append((x, y))
            continue
        step = step_of[upper]
        for start in range(0, len(args) - step + 1, step):
            chunk = args[start : start + step]
            if command.islower():  # relative form: offsets from the current point
                if upper == "H":
                    chunk = [x + chunk[0]]
                elif upper == "V":
                    chunk = [y + chunk[0]]
                else:
                    chunk = [v + (x if k % 2 == 0 else y) for k, v in enumerate(chunk)]
            if upper == "H":
                x = chunk[0]
            elif upper == "V":
                y = chunk[0]
            else:
                points.extend(zip(chunk[0::2], chunk[1::2]))
                x, y = points[-1]
                continue
            points.append((x, y))
    return points


def bbox(strokes: list[str]) -> list[float]:
    """Tile frame ``[x, y, w, h]`` on the 109×109 canvas, rounded to 0.1."""
    xs: list[float] = []
    ys: list[float] = []
    for d in strokes:
        for px, py in path_points(d):
            xs.append(px)
            ys.append(py)
    x0, y0, x1, y1 = min(xs), min(ys), max(xs), max(ys)
    return [round(x0, 1), round(y0, 1), round(x1 - x0, 1), round(y1 - y0, 1)]


def rest_of(root: ET.Element) -> list[str]:
    """Stroke paths the root holds itself: part of no tile."""
    return [path.get("d", "") for path in root if path.tag == "path"]


def tile_of(node: ET.Element) -> dict:
    strokes = [path.get("d", "") for path in node.iter() if path.tag == "path"]
    element = node.get(KANJIVG_NS + "element")
    return {
        "e": element if element and len(element) == 1 else None,
        "p": node.get(KANJIVG_NS + "position"),
        "s": strokes,
        "b": bbox(strokes),
    }


def metadata_from_radicals(radicals: dict) -> dict[str, dict]:
    """``elements`` records of the first run, keyed by element character."""
    elements: dict[str, dict] = {}
    for key, record in radicals.get("radicals", {}).items():
        if len(key) != 1:
            continue
        elements[key] = {
            field: record[field]
            for field in METADATA_FIELDS
            if record.get(field) not in (None, "")
        }
    return elements


def build_dictionary(
    roots: dict[str, ET.Element], corpus: list[str], elements: dict[str, dict]
) -> dict:
    corpus_set = set(corpus)
    kanji: dict[str, dict] = {}
    for char in corpus:
        # A kanji absent from the release has neither tiles nor strokes. The
        # simplest signs (一, 人, 日) are strokes only: no groups to cut, so
        # no tiles and no constructor, and every stroke in ``rest``.
        root = roots.get("%05x" % ord(char))
        kanji[char] = {
            "tiles": []
            if root is None
            else [tile_of(t) for t in cut(root, corpus_set)],
            "rest": [] if root is None else rest_of(root),
        }
    return {"source": SOURCE, "kanji": kanji, "elements": elements}


def tile_distribution(dictionary: dict) -> list[tuple[int, int]]:
    counts: dict[int, int] = {}
    for record in dictionary["kanji"].values():
        n = len(record["tiles"])
        counts[n] = counts.get(n, 0) + 1
    return sorted(counts.items())


def build(xml_gz: Path | None) -> int:
    cdn_dir = corpus_dir()
    corpus = corpus_kanji(cdn_dir)
    out_path = cdn_dir / REL_PATH
    if out_path.exists():
        elements = json.loads(out_path.read_text(encoding="utf-8")).get("elements", {})
    else:
        radicals_path = cdn_dir / RADICALS_PATH
        if not radicals_path.exists():
            raise SystemExit(
                f"{RADICALS_PATH} is absent: nothing to carry the element metadata from"
            )
        elements = metadata_from_radicals(
            json.loads(radicals_path.read_text(encoding="utf-8"))
        )
    dictionary = build_dictionary(kanji_roots(release_bytes(xml_gz)), corpus, elements)
    out_path.write_text(
        json.dumps(dictionary, ensure_ascii=False, separators=(",", ":")),
        encoding="utf-8",
    )
    used = {
        tile["e"] for record in dictionary["kanji"].values() for tile in record["tiles"]
    }
    used.discard(None)
    print(f"kanji: {len(dictionary['kanji'])}/{len(corpus)}")
    print(f"tiles: {tile_distribution(dictionary)}")
    print(f"elements: {len(used)} on tiles, {len(used & set(elements))} with metadata")
    with_rest = [ch for ch, rec in dictionary["kanji"].items() if rec["rest"]]
    rest = sum(len(dictionary["kanji"][ch]["rest"]) for ch in with_rest)
    print(f"rest strokes: {rest} in {len(with_rest)} kanji")
    print(f"size: {out_path.stat().st_size} bytes")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--xml-gz",
        type=Path,
        default=None,
        help="local copy of the pinned release (default: download)",
    )
    args = parser.parse_args()
    return build(args.xml_gz)


if __name__ == "__main__":
    sys.exit(main())
