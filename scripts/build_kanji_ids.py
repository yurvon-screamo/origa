"""Build ``dictionary/kanji_ids.json``: kanji → IDS (ideographic description sequence).

Source: Wikidata property P5753 «ideographic description sequence», CC0
(Wikidata:Licensing: all structured data is released into the public domain).
One kanji maps to one sequence, the shortest of its recorded ones.

How Wikidata stores a sequence (uwuwu #3447): one statement per sequence
element, each holding one item (an IDS operator or a component) with the
P1545 «series ordinal» qualifier. The ordinal 0 carries the kanji itself.
Alternative decompositions are marked with a P518 qualifier on every element
of the variant; the unqualified statements form the main sequence. When two
elements still share an ordinal, the glyph with the lowest code point wins.

The file is machine-local corpus state (see ``_cdn_corpus``). Deploy it with
``deploy_cdn.py``; clients read the blob ``dictionary/kanji_ids.rkyv`` built by
``cargo run -p utils -- build-cdn-rkyv``.

Usage::

    python scripts/build_kanji_ids.py                 # fetch from Wikidata and build
    python scripts/build_kanji_ids.py --rows-dir DIR  # reuse fetched rows (no network)

Needs fonttools for the tile check (``uv run --with fonttools --project
scripts python scripts/build_kanji_ids.py``), run AFTER
``scripts/subset_fonts.py``: the record set depends on the shipped font.
"""

from __future__ import annotations

import argparse
import json
import sys
import time
import urllib.parse
import urllib.request
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _cdn_corpus import corpus_dir  # noqa: E402

REL_PATH = Path("dictionary") / "kanji_ids.json"
LABEL_LANGUAGES = ("mul", "zh-hant", "zh-hans", "ja", "zh")
ENDPOINT = "https://query.wikidata.org/sparql"
USER_AGENT = "origa-kanji-ids/1.0 (github yurvon-screamo/origa)"
IDC_OPERATORS = frozenset("⿰⿱⿲⿳⿴⿵⿶⿷⿸⿹⿺⿻")
COVERAGE_FLOOR = 0.95


def glyph(part_labels: dict[str, dict[str, str]], qid: str) -> str | None:
    """One character the component item stands for, by label language priority."""
    labels = part_labels.get(qid, {})
    for language in LABEL_LANGUAGES:
        value = labels.get(language)
        if value and len(value) == 1:
            return value
    return None


ARITY = {op: 2 for op in "⿰⿱⿴⿵⿶⿷⿸⿹⿺⿻"} | {"⿲": 3, "⿳": 3}


def well_formed(ids: str) -> bool:
    """Whether `ids` parses: every operator has its operands, nothing trails.

    The same check the client parser applies; a record that fails here is
    dropped there, so it must not be written.
    """
    position = 0

    def node() -> bool:
        nonlocal position
        if position >= len(ids):
            return False
        op = ids[position]
        position += 1
        if op not in ARITY:
            return True
        return all(node() for _ in range(ARITY[op]))

    return node() and position == len(ids)


def sequences(elements: set[tuple[int, str]]) -> list[str]:
    """Well-formed IDS strings of one variant.

    Two elements sharing an ordinal are alternatives of different
    decompositions that Wikidata stored without the P518 key (力, 島,
    食): every combination is tried and only the ones that parse are
    kept.
    """
    by_ordinal: dict[int, list[str]] = defaultdict(list)
    for ordinal, part in elements:
        if ordinal > 0:
            by_ordinal[ordinal].append(part)
    if not by_ordinal:
        return []
    combos: list[str] = [""]
    for ordinal in sorted(by_ordinal):
        combos = [
            head + part for head in combos for part in sorted(set(by_ordinal[ordinal]))
        ]
    return [ids for ids in combos if well_formed(ids)]


def assemble(
    char_qids: dict[str, str],
    statements: list[dict],
    part_labels: dict[str, dict[str, str]],
) -> dict[str, str]:
    """Kanji → the shortest well-formed IDS.

    ``statements`` rows are SPARQL bindings ``c``, ``ord``, ``part`` plus an
    optional ``grp`` (the P518 variant key). A kanji whose every variant
    is the bare kanji, or whose elements form no string that parses, gets
    no record: it has no constructor step on the client.
    """
    variants: dict[str, dict[str, set[tuple[int, str]]]] = defaultdict(
        lambda: defaultdict(set)
    )
    for row in statements:
        part = glyph(part_labels, row["part"]["value"].rsplit("/", 1)[-1])
        if part:
            variants[row["c"]["value"]][row.get("grp", {}).get("value", "")].add(
                (int(row["ord"]["value"]), part)
            )
    result: dict[str, str] = {}
    rejected: list[str] = []
    for kanji, uri in char_qids.items():
        found = {
            ids
            for elements in variants.get(uri, {}).values()
            for ids in sequences(elements)
            if ids[0] in IDC_OPERATORS
        }
        if found:
            result[kanji] = min(found, key=lambda ids: (len(ids), ids))
        elif any(elements for elements in variants.get(uri, {}).values()):
            rejected.append(kanji)
    if rejected:
        # Elements exist but no combination parses (力 ⿻丿, 鬼 ⿱甶⿺儿):
        # the kanji has no constructor step. Loud, never silent.
        print(f"no well-formed IDS for {len(rejected)} kanji: {''.join(rejected)}")
    return result


def query(select: str, where: str) -> list[dict]:
    """One SPARQL SELECT with retries; the endpoint throttles and drops long
    connections under load."""
    data = urllib.parse.urlencode(
        {"query": f"SELECT {select} WHERE {{ {where} }}", "format": "json"}
    )
    request = urllib.request.Request(
        ENDPOINT, data=data.encode(), headers={"User-Agent": USER_AGENT}
    )
    delay = 10
    for _ in range(6):
        try:
            with urllib.request.urlopen(request, timeout=240) as response:
                return json.load(response)["results"]["bindings"]
        except (OSError, ValueError):
            print(f"  endpoint unavailable, retry in {delay}s", flush=True)
            time.sleep(delay)
            delay = min(delay * 2, 120)
    raise SystemExit("Wikidata query service did not answer")


def _chunks(items: list, size: int) -> list[list]:
    return [items[i : i + size] for i in range(0, len(items), size)]


def fetch(kanji: list[str], rows_dir: Path | None) -> tuple[dict, list, dict]:
    """(char → QID, statement rows, component labels), cached in ``rows_dir``."""
    cache = _cache(rows_dir)

    def char_rows() -> list:
        rows = []
        # Chunks of 50 kanji keep the URL under the endpoint's length limit.
        for chunk in _chunks(kanji, 50):
            values = " ".join(
                f'"{char}"@{language}'
                for char in chunk
                for language in LABEL_LANGUAGES + ("zh", "en")
            )
            rows += query(
                "DISTINCT ?c ?cl",
                f"VALUES ?cl {{ {values} }} ?c rdfs:label ?cl . ?c wdt:P5753 ?x .",
            )
        return rows

    def statement_rows() -> list:
        rows = []
        # The whole export in one answer is cut mid-body; split by QID prefix.
        for digit in "123456789":
            prefix = (
                f'FILTER(STRSTARTS(STR(?c), "http://www.wikidata.org/entity/Q{digit}"))'
            )
            rows += query(
                "?c ?st ?ord ?part ?grp",
                f"?c p:P5753 ?st . {prefix} ?st ps:P5753 ?part ; pq:P1545 ?ord"
                " OPTIONAL { ?st pq:P518 ?grp }",
            )
        return rows

    def part_labels() -> dict:
        parts = sorted({row["part"]["value"] for row in statements})
        labels: dict[str, dict[str, str]] = {}
        languages = ", ".join(f'"{lang}"' for lang in LABEL_LANGUAGES)
        for chunk in _chunks(parts, 100):
            values = " ".join(f"<{uri}>" for uri in chunk)
            for row in query(
                "?part ?pl",
                f"VALUES ?part {{ {values} }} ?part rdfs:label ?pl"
                f" FILTER(lang(?pl) IN ({languages}))",
            ):
                qid = row["part"]["value"].rsplit("/", 1)[-1]
                labels.setdefault(qid, {})[row["pl"]["xml:lang"]] = row["pl"]["value"]
        return labels

    chars = cache("char_rows.json", char_rows)
    statements = cache("statements.json", statement_rows)
    return (
        {row["cl"]["value"]: row["c"]["value"] for row in chars},
        statements,
        cache("part_labels.json", part_labels),
    )


def _cache(rows_dir: Path | None):
    """Read a fetched artifact from ``rows_dir``, or build and store it."""

    def cached(name: str, build) -> object:
        path = rows_dir / name if rows_dir else None
        if path and path.is_file():
            return json.loads(path.read_text())
        value = build()
        if path:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps(value, ensure_ascii=False))
        return value

    return cached


def font_glyphs() -> set[str] | None:
    """Code points the shipped JP face can draw, or None when the font
    subset is not on this machine (`scripts/subset_fonts.py` builds it)."""
    from fontTools.ttLib import TTFont

    glyphs: set[str] = set()
    found = False
    for pattern in (
        "noto-sans-jp-400-*.woff2",
        "origa-han-basic-*.woff2",
        "origa-han-extra-*.woff2",
    ):
        for face in sorted((corpus_dir() / "fonts").glob(pattern)):
            glyphs |= {chr(cp) for cp in TTFont(face).getBestCmap()}
            found = True
    return glyphs if found else None


def drawable(ids: dict[str, str], glyphs: set[str] | None) -> dict[str, str]:
    """Records whose every component the JP face can draw.

    A tile without a glyph is an empty square the learner cannot tell
    from its neighbours (uwuwu #3447 review): such a kanji gets no
    record and so no constructor step. SIP components (U+20000+) are
    covered by the same rule — no Noto CJK face carries them.
    """
    if glyphs is None:
        print("WARNING: JP font subset not found, tile drawability not checked")
        return ids
    kept: dict[str, str] = {}
    dropped: list[str] = []
    for kanji, seq in ids.items():
        parts = {ch for ch in seq if ch not in IDC_OPERATORS}
        if parts <= glyphs:
            kept[kanji] = seq
        else:
            dropped.append(kanji)
    if dropped:
        print(f"records with a component the font cannot draw: {len(dropped)}")
    return kept


def build(rows_dir: Path | None) -> int:
    kanji_json = json.loads((corpus_dir() / "dictionary" / "kanji.json").read_text())
    kanji = [entry["kanji"] for entry in kanji_json["kanji"]]
    char_qids, statements, part_labels = fetch(kanji, rows_dir)
    records = assemble(char_qids, statements, part_labels)
    # Every component of the unfiltered records, for the tiles-font
    # subset (`scripts/subset_fonts.py`): the shipped file below is
    # already filtered by what the fonts can draw, so the font pass
    # needs the pre-filter set from somewhere. Corpus-local, not deployed.
    all_components = sorted(
        {ch for seq in records.values() for ch in seq if ch not in IDC_OPERATORS}
    )
    (corpus_dir() / "dictionary" / "kanji_ids_components.txt").write_text(
        "".join(all_components), encoding="utf-8"
    )
    # The floor guards the DATA: a kanji Wikidata describes must reach the
    # client. How many get a constructor is a property of the font and
    # the stroke rule, reported, not gated (uwuwu #3447 review round 1).
    coverage = len(set(records) & set(kanji)) / len(kanji)
    ids = drawable(records, font_glyphs())
    print(f"kanji_ids: {len(records)} of {len(kanji)} kanji, coverage {coverage:.2%}")
    print(
        f"constructor tiles drawable in the JP font: {len(ids)} "
        f"({len(ids) / len(kanji):.2%} of kanji)"
    )
    print(f"without a constructor: {''.join(k for k in kanji if k not in ids)}")
    document = {
        "source": "Wikidata P5753 (ideographic description sequence),"
        " https://www.wikidata.org/wiki/Property:P5753",
        "license": "CC0-1.0 (Wikidata:Licensing: all structured data is in the public domain)",
        "ids": {char: ids[char] for char in sorted(ids)},
    }
    target = corpus_dir() / REL_PATH
    target.write_text(json.dumps(document, ensure_ascii=False, separators=(",", ":")))
    print(f"written {target}")
    return 0 if coverage >= COVERAGE_FLOOR else 1


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--rows-dir", type=Path, help="reuse or cache fetched rows here"
    )
    args = parser.parse_args()
    return build(args.rows_dir)


if __name__ == "__main__":
    raise SystemExit(main())
