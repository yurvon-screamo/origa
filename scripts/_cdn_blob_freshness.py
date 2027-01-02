"""Freshness of the pre-parsed blobs shipped with the corpus.

rkyv and deflated blobs must be newer than their sources and carry the
schema version the client reads. Each *_freshness_problems names the
stale blobs; assert_rkyv_blobs_fresh fails the deploy on any, and the
regenerate_* steps rebuild them before the manifest hashes them.
"""

from __future__ import annotations

from pathlib import Path
import hashlib
import sys
import zlib

from _cdn_manifest import PHRASE_BUNDLE_COUNT


# --- Pre-parsed rkyv blobs (furigana, vocabulary) ----------------------------
#
# Blobs are built offline by `cargo run -p utils -- build-cdn-rkyv` from the
# editable sources. Clients load them instead of parsing text/JSON on every
# cold start. Each blob header embeds sha256 of its concatenated sources, so
# freshness is verifiable without re-parsing the payload: a stale (or
# missing) blob next to changed sources aborts the deploy instead of
# silently serving an outdated dictionary to every client.

RKYV_MAGIC = b"ORFG"


RKYV_HEADER_LEN = 72


# Keep in sync with origa/src/dictionary/cdn_blob.rs — schema versions are
# per-family now (uwuwu #1484): SCHEMA_VERSION=2 is the global generation
# (v2: VocabularyInfo gained vi/ko fields when the KO/VI chunks shipped),
# DEFLATED_RKYV_SCHEMA_VERSION=3 marks vocabulary/pitch blobs stored
# deflate-wrapped whole (readers inflate before the header check).
RKYV_SCHEMA_VERSION = 2


RKYV_DEFLATED_SCHEMA_VERSION = 3


RKYV_BLOB_SOURCES: dict[str, list[str]] = {
    "dictionaries/JmdictFurigana.rkyv": ["dictionaries/JmdictFurigana.txt"],
    "phrases/phrase_index.rkyv": ["phrases/phrase_index.json"],
}


# Deflated-rkyv generation blobs (uwuwu #1484): stored as
# deflate(build_blob(...)) — the freshness check inflates first. The
# vocabulary guard binds to the concatenated chunk hashes in path order;
# pitch binds to its single JSON source.
DEFLATED_RKYV_BLOB_SOURCES: dict[str, list[str]] = {
    "dictionary/vocabulary.rkyv": [
        f"dictionary/chunk_{index:02d}.json" for index in range(1, 12)
    ],
    "pitch/index.rkyv": ["pitch/index.json"],
}


# Deflated-JSON blobs: payload = the source JSON verbatim, manifest guard
# binds the blob to the source JSON — a VERSIONED_FILES path that ships in
# the client manifest (uwuwu #1451 pattern, generalized in #1484).
DEFLATED_JSON_BLOB_SOURCES: dict[str, str] = {
    "grammar/grammar_v3.rkyv": "grammar/grammar_v3.json",
    "dictionary/kanji.rkyv": "dictionary/kanji.json",
    "dictionary/radicals.rkyv": "dictionary/radicals.json",
    "dictionary/kanji_components.rkyv": "dictionary/kanji_components.json",
}


# Deflated precompute blobs (#521): stored deflate-compressed on the CDN
# (string-heavy payloads shrink to ~a quarter). Their source hash also
# includes the tokenizer inputs so a dictionary bump forces regeneration.
# Keep in sync with the OTHER copies of the dictionary version:
# SUDACHIDICT_DIR in origa, origa_ui/build.rs and VERSIONED_FILES above —
# a forgotten bump fails loud here (freshness hash mismatch), but every
# copy must move together.
SUDACHIDICT_DIR_NAME = "sudachidict-20260723"


def grammar_precompute_source(cdn_dir: Path) -> tuple[bytes, bytes] | None:
    """Byte strings the grammar precompute header binds to.

    Mirrors utils build-grammar-precompute: builder source = grammar_v3.json
    plus `|sudachidict:<dir>|furigana:<sha256(JmdictFurigana.txt)>`; the
    grammar JSON bytes are also returned separately for the client-side
    manifest_guard check. Returns None when an input file is missing
    (reported as a problem).
    """
    grammar_path = cdn_dir / "grammar/grammar_v3.json"
    if not grammar_path.is_file():
        return None
    grammar = grammar_path.read_bytes()
    furigana = cdn_dir / "dictionaries/JmdictFurigana.txt"
    if not furigana.is_file():
        return None
    parts: list[bytes] = [grammar]
    parts.append(b"|sudachidict:" + SUDACHIDICT_DIR_NAME.encode())
    parts.append(b"|furigana:" + hashlib.sha256(furigana.read_bytes()).digest())
    return b"".join(parts), grammar


def inflate_deflated(blob_path: Path) -> bytes:
    """Raw-deflate a stored blob back to its built form."""
    decompressor = zlib.decompressobj(wbits=-15)
    return decompressor.decompress(blob_path.read_bytes()) + decompressor.flush()


def parse_rkyv_header(blob_path: Path) -> tuple[int, bytes]:
    """Return (schema_version, source_sha256_raw) or raise ValueError."""
    data = blob_path.read_bytes()
    if len(data) < RKYV_HEADER_LEN:
        raise ValueError(f"shorter than the {RKYV_HEADER_LEN}-byte header")
    if data[:4] != RKYV_MAGIC:
        raise ValueError("magic mismatch")
    schema_version = int.from_bytes(data[4:8], "little")
    return schema_version, data[8:40]


def rkyv_blob_freshness_problems(cdn_dir: Path) -> list[str]:
    """Freshness check for every raw rkyv blob: existing file, current schema,
    header source hash == sha256 of the concatenated on-disk sources."""
    problems: list[str] = []
    for blob_path, source_paths in RKYV_BLOB_SOURCES.items():
        blob = cdn_dir / blob_path
        if not blob.is_file():
            problems.append(f"{blob_path}: missing (run utils build-cdn-rkyv)")
            continue
        try:
            schema_version, header_source_sha = parse_rkyv_header(blob)
        except ValueError as e:
            problems.append(f"{blob_path}: unreadable header ({e})")
            continue
        if schema_version != RKYV_SCHEMA_VERSION:
            problems.append(
                f"{blob_path}: schema {schema_version} != {RKYV_SCHEMA_VERSION}"
            )
            continue

        hasher = hashlib.sha256()
        for source_path in source_paths:
            source_file = cdn_dir / source_path
            if not source_file.is_file():
                problems.append(f"{blob_path}: source {source_path} not found")
                break
            hasher.update(source_file.read_bytes())
        else:
            if hasher.digest() != header_source_sha:
                problems.append(f"{blob_path}: stale relative to {source_paths}")
    return problems


def inflated_header(inflated: bytes) -> tuple[int, bytes]:
    """(schema_version, source_sha256_raw) from inflated blob bytes."""
    if len(inflated) < RKYV_HEADER_LEN or inflated[:4] != RKYV_MAGIC:
        raise ValueError("unreadable header")
    return int.from_bytes(inflated[4:8], "little"), inflated[8:40]


def read_fresh_header(
    cdn_dir: Path, blob_rel: str, rebuild_hint: str, expected_schema: int
) -> tuple[bytes, bytes] | list[str]:
    """Inflate a stored blob and read its header, or name the problems.

    Every deflated blob starts with the same 72-byte header, so one
    reader serves them all: the file exists, inflates, carries the magic
    and the expected schema. Returns the inflated bytes with the header's
    source hash, or the problem list of the first failed step.
    """
    blob = cdn_dir / blob_rel
    if not blob.is_file():
        return [f"{blob_rel}: missing ({rebuild_hint})"]
    try:
        inflated = inflate_deflated(blob)
    except zlib.error as e:
        return [f"{blob_rel}: not deflated ({e})"]
    try:
        schema_version, header_source_sha = inflated_header(inflated)
    except ValueError as e:
        return [f"{blob_rel}: {e}"]
    if schema_version != expected_schema:
        return [f"{blob_rel}: schema {schema_version} != {expected_schema}"]
    return inflated, header_source_sha


def deflated_blob_freshness_problems(
    cdn_dir: Path,
    blob_rel: str,
    source_paths: list[str],
    expected_schema: int,
) -> list[str]:
    """Shared inflate-aware freshness verdict for one deflated blob:
    inflate the stored bytes, verify magic + schema + header source hash
    over the concatenated on-disk sources, and the manifest guard over the
    sources' hex hashes in path order — the same derivation the builder and
    the client's `cdn_blob::manifest_guard_from_hex_hashes` use. Covers the
    deflated-rkyv generation (vocabulary/pitch, uwuwu #1484), the
    deflated-JSON blobs (grammar/kanji/radicals/components, #1484) and the phrase data
    bundles (#1451)."""
    header = read_fresh_header(
        cdn_dir, blob_rel, "run utils build-cdn-rkyv", expected_schema
    )
    if isinstance(header, list):
        return header
    inflated, header_source_sha = header
    hasher = hashlib.sha256()
    per_file_hex: list[str] = []
    for source_path in source_paths:
        source_file = cdn_dir / source_path
        if not source_file.is_file():
            return [f"{blob_rel}: source {source_path} not found"]
        source_bytes = source_file.read_bytes()
        hasher.update(source_bytes)
        per_file_hex.append(hashlib.sha256(source_bytes).hexdigest())
    if hasher.digest() != header_source_sha:
        return [f"{blob_rel}: stale relative to {source_paths}"]

    expected_guard = hashlib.sha256("".join(per_file_hex).encode()).digest()
    if expected_guard != inflated[40:72]:
        return [f"{blob_rel}: manifest_guard mismatch against the source hashes"]
    return []


def deflated_rkyv_blob_freshness_problems(cdn_dir: Path) -> list[str]:
    """Freshness checks for the deflated-rkyv generation blobs (uwuwu #1484)."""
    problems: list[str] = []
    for blob_rel, source_paths in DEFLATED_RKYV_BLOB_SOURCES.items():
        problems += deflated_blob_freshness_problems(
            cdn_dir, blob_rel, source_paths, RKYV_DEFLATED_SCHEMA_VERSION
        )
    return problems


def deflated_json_blob_freshness_problems(cdn_dir: Path) -> list[str]:
    """Freshness checks for the deflated-JSON blobs (uwuwu #1484)."""
    problems: list[str] = []
    for blob_rel, source_rel in DEFLATED_JSON_BLOB_SOURCES.items():
        problems += deflated_blob_freshness_problems(
            cdn_dir, blob_rel, [source_rel], RKYV_SCHEMA_VERSION
        )
    return problems


def grammar_precompute_freshness_problems(cdn_dir: Path) -> list[str]:
    """Freshness check for the deflated v3 grammar precompute blob.

    Mirrors the builder and the phrase v3 check: inflate the stored bytes,
    then verify schema and the header source hash over grammar_v3.json
    plus the tokenizer inputs.
    """
    header = read_fresh_header(
        cdn_dir,
        "grammar/grammar_precompute_v3.rkyv",
        "run utils build-grammar-precompute",
        RKYV_SCHEMA_VERSION,
    )
    if isinstance(header, list):
        return header
    inflated, header_source_sha = header
    source = grammar_precompute_source(cdn_dir)
    if source is None:
        return ["grammar/grammar_precompute_v3.rkyv: source inputs missing"]
    source_bytes, grammar_bytes = source
    if hashlib.sha256(source_bytes).digest() != header_source_sha:
        return ["grammar/grammar_precompute_v3.rkyv: stale relative to its sources"]
    # Client-side symmetry: the builder embeds
    # manifest_guard = sha256(hex(sha256(grammar_v3.json))) — exactly what a
    # fetched-manifest client verifies (cdn_blob::manifest_guard_from_hex_hashes).
    expected_guard = hashlib.sha256(
        hashlib.sha256(grammar_bytes).hexdigest().encode()
    ).digest()
    if expected_guard != inflated[40:72]:
        return ["grammar/grammar_precompute_v3.rkyv: manifest_guard mismatch"]
    return []


def phrase_index_v3_freshness_problems(cdn_dir: Path) -> list[str]:
    """Freshness check for the deflated v3 phrase index blob (#535).

    Mirrors the builder: inflate the stored bytes, then verify the header
    (schema + sha256 of phrases/phrase_index.json — the blob carries no
    tokenizer inputs, the index is derived from the JSON alone).
    """
    header = read_fresh_header(
        cdn_dir,
        "phrases/phrase_index.v3.rkyv",
        "run utils build-cdn-rkyv",
        RKYV_SCHEMA_VERSION,
    )
    if isinstance(header, list):
        return header
    _inflated, header_source_sha = header
    source = cdn_dir / "phrases/phrase_index.json"
    if not source.is_file():
        return ["phrases/phrase_index.v3.rkyv: source phrase_index.json not found"]
    if hashlib.sha256(source.read_bytes()).digest() != header_source_sha:
        return ["phrases/phrase_index.v3.rkyv: stale relative to phrase_index.json"]
    return []


def phrase_bundle_blob_freshness_problems(cdn_dir: Path) -> list[str]:
    """Freshness checks for the deflated phrase data bundle blobs (uwuwu
    #1451): the guard binds each blob to phrases/data_bundle_N.json — the
    VERSIONED_FILES source whose hash ships in the client manifest
    (chunk files are SYNC_DIR content and never reach the manifest)."""
    problems: list[str] = []
    for index in range(PHRASE_BUNDLE_COUNT):
        problems += deflated_blob_freshness_problems(
            cdn_dir,
            f"phrases/data_bundle_{index}.v3.rkyv",
            [f"phrases/data_bundle_{index}.json"],
            RKYV_SCHEMA_VERSION,
        )
    return problems


def assert_rkyv_blobs_fresh(cdn_dir: Path) -> None:
    problems = rkyv_blob_freshness_problems(cdn_dir)
    problems += grammar_precompute_freshness_problems(cdn_dir)
    problems += phrase_index_v3_freshness_problems(cdn_dir)
    problems += phrase_bundle_blob_freshness_problems(cdn_dir)
    problems += deflated_rkyv_blob_freshness_problems(cdn_dir)
    problems += deflated_json_blob_freshness_problems(cdn_dir)
    if problems:
        for problem in problems:
            print(f"ERROR: rkyv blob freshness: {problem}", file=sys.stderr)
        sys.exit(1)
