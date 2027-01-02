"""Regression tests for ``deploy_cdn.py``.

The ``compute_files_to_upload(force=True)`` behaviour is the fix for the CDN
consistency bug (issue #178 follow-up): when the remote manifest is current but
the underlying S3 objects are stale, manifest-only comparison would falsely
report "no changes" and the CDN would stay broken. ``--force`` must mark every
local file as changed regardless of remote state.

These tests are pure-dict and have no dependency on the gitignored ``cdn/``
store, the network, or AWS credentials.
"""

from __future__ import annotations

import hashlib
import json
import subprocess
import sys
import zlib
from pathlib import Path

import pytest

from deploy_cdn import (
    DEFLATED_JSON_BLOB_SOURCES,
    DEFLATED_RKYV_BLOB_SOURCES,
    PHRASE_BUNDLE_COUNT,
    RKYV_BLOB_SOURCES,
    RKYV_DEFLATED_SCHEMA_VERSION,
    RKYV_SCHEMA_VERSION,
    TARGETED_SYNC_DIRS,
    VERSIONED_FILES,
    build_sync_plans,
    cache_control_mismatches,
    classify_changed_paths,
    collect_versioned_files,
    compare_manifests,
    compute_files_to_upload,
    enforce_expect_only,
    expect_only_violations,
    filter_sync_plan_to_scope,
    intersecting_sync_dirs,
    normalize_expect_only_prefixes,
    normalize_paths_prefixes,
    svg_body_plausible,
    targeted_allowed_dirs,
    targeted_refusal_keys,
    print_multi_origin_warning,
    print_sync_preflight_summary,
    unified_deploy_keys,
    deflated_json_blob_freshness_problems,
    deflated_rkyv_blob_freshness_problems,
    generate_manifest,
    parse_rkyv_header,
    phrase_bundle_blob_freshness_problems,
    rkyv_blob_freshness_problems,
    sha256_hex,
)
from _cdn_verify import MANIFEST_ERROR


def _manifest(overrides: dict[str, str] | None = None) -> dict[str, object]:
    """Build a manifest dict over the full VERSIONED_FILES list.

    Every file defaults to ``"default"``; pass ``overrides`` to vary specific
    entries. This keeps tests independent of how many versioned files ship.
    """
    files = {path: "default" for path in VERSIONED_FILES}
    if overrides:
        files.update(overrides)
    return {"version": 1, "files": files}


# ---------------------------------------------------------------------------
# compute_files_to_upload — force mode (the bug fix)
# ---------------------------------------------------------------------------


def test_force_marks_all_files_changed_with_current_remote():
    local = _manifest()
    remote = _manifest()

    changed, unchanged = compute_files_to_upload(local, remote, force=True)

    assert len(changed) == len(VERSIONED_FILES)
    assert set(changed) == set(VERSIONED_FILES)
    assert unchanged == []


def test_force_marks_all_files_changed_with_none_remote():
    local = _manifest()

    changed, unchanged = compute_files_to_upload(local, None, force=True)

    assert set(changed) == set(VERSIONED_FILES)
    assert unchanged == []


def test_force_ignores_hash_mismatch_with_remote():
    local = _manifest({"grammar/grammar_v3.json": "local_hash"})
    remote = _manifest({"grammar/grammar_v3.json": "remote_hash"})

    changed, unchanged = compute_files_to_upload(local, remote, force=True)

    assert unchanged == []
    assert len(changed) == len(VERSIONED_FILES)


# ---------------------------------------------------------------------------
# compute_files_to_upload — default mode (backward compat)
# ---------------------------------------------------------------------------


def test_default_with_none_remote_treats_all_as_changed():
    local = _manifest()

    changed, unchanged = compute_files_to_upload(local, None, force=False)

    assert set(changed) == set(VERSIONED_FILES)
    assert unchanged == []


def test_default_reports_only_hash_diff_as_changed():
    changed_path = "grammar/grammar_v3.json"
    local = _manifest({changed_path: "new_hash"})
    remote = _manifest()

    changed, unchanged = compute_files_to_upload(local, remote, force=False)

    assert changed == [changed_path]
    assert changed_path not in unchanged
    assert len(unchanged) == len(VERSIONED_FILES) - 1


def test_default_with_identical_remote_reports_no_changes():
    local = _manifest()

    changed, unchanged = compute_files_to_upload(local, local, force=False)

    assert changed == []
    assert set(unchanged) == set(VERSIONED_FILES)


def test_default_treats_missing_remote_entry_as_changed():
    changed_path = "dictionary/kanji.json"
    local = _manifest()
    remote = _manifest()
    remote["files"].pop(changed_path)

    changed, unchanged = compute_files_to_upload(local, remote, force=False)

    assert changed == [changed_path]
    assert changed_path not in unchanged


# ---------------------------------------------------------------------------
# compare_manifests (delegates for force=False)
# ---------------------------------------------------------------------------


def test_compare_manifests_returns_all_keys_when_remote_is_none():
    local = _manifest()

    changed, unchanged = compare_manifests(local, None)

    assert set(changed) == set(VERSIONED_FILES)
    assert unchanged == []


# ---------------------------------------------------------------------------
# _cdn_verify sentinel contract
# ---------------------------------------------------------------------------


def test_manifest_error_sentinel_is_distinct_from_problem_counts():
    # A valid problem count is >= 0; the sentinel must not collide with that
    # so callers can tell "manifest broken" from "N files mismatched".
    assert MANIFEST_ERROR < 0


# ---------------------------------------------------------------------------
# rkyv blob freshness (deploy-time guard against stale pre-parsed blobs)
# ---------------------------------------------------------------------------


def _write_blob(path: Path, schema_version: int, source_sha: bytes) -> None:
    header = b"ORFG" + schema_version.to_bytes(4, "little") + source_sha + b"\x00" * 32
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(header + b"payload")


def _sources_with_content(tmp_path: Path, furigana: bytes, chunk: bytes) -> None:
    (tmp_path / "dictionaries").mkdir(exist_ok=True)
    (tmp_path / "dictionary").mkdir(exist_ok=True)
    (tmp_path / "dictionaries/JmdictFurigana.txt").write_bytes(furigana)
    for index in range(1, 12):
        (tmp_path / f"dictionary/chunk_{index:02d}.json").write_bytes(chunk)
    (tmp_path / "phrases").mkdir(exist_ok=True)
    (tmp_path / "phrases/phrase_index.json").write_bytes(PHRASE_INDEX_CONTENT)
    (tmp_path / "pitch").mkdir(exist_ok=True)
    (tmp_path / "pitch/index.json").write_bytes(PITCH_INDEX_CONTENT)


FURIGANA_CONTENT = b"\xe6\x8c\x87|yubi|0:yubi\n"
CHUNK_CONTENT = b'{"word": {}}'
PHRASE_INDEX_CONTENT = b'{"phrases": []}'
PITCH_INDEX_CONTENT = b'{"pitch": []}'


def test_fresh_blobs_produce_no_problems(tmp_path: Path):
    # Arrange
    _sources_with_content(tmp_path, FURIGANA_CONTENT, CHUNK_CONTENT)
    furigana_sha = hashlib.sha256(FURIGANA_CONTENT).digest()
    _write_blob(
        tmp_path / "dictionaries/JmdictFurigana.rkyv", RKYV_SCHEMA_VERSION, furigana_sha
    )
    _write_blob(
        tmp_path / "phrases/phrase_index.rkyv",
        RKYV_SCHEMA_VERSION,
        hashlib.sha256(PHRASE_INDEX_CONTENT).digest(),
    )

    # Act
    problems = rkyv_blob_freshness_problems(tmp_path)

    # Assert
    assert problems == []


def test_missing_blob_is_reported(tmp_path: Path):
    # Arrange: sources exist, no blobs at all
    _sources_with_content(tmp_path, FURIGANA_CONTENT, CHUNK_CONTENT)

    # Act
    problems = rkyv_blob_freshness_problems(tmp_path)

    # Assert
    assert len(problems) == len(RKYV_BLOB_SOURCES)
    assert all("missing" in problem for problem in problems)


def _write_fresh_blobs(tmp_path: Path) -> None:
    """Write every raw rkyv blob with headers matching the on-disk sources,
    then the deflated-rkyv generation blobs (#1484) — vocabulary/pitch now
    ship deflate-wrapped and their freshness runs through the inflate-aware
    check."""
    _write_blob(
        tmp_path / "dictionaries/JmdictFurigana.rkyv",
        RKYV_SCHEMA_VERSION,
        hashlib.sha256(FURIGANA_CONTENT).digest(),
    )
    _write_blob(
        tmp_path / "phrases/phrase_index.rkyv",
        RKYV_SCHEMA_VERSION,
        hashlib.sha256(PHRASE_INDEX_CONTENT).digest(),
    )
    sources: dict[str, list[bytes]] = {
        "dictionary/vocabulary.rkyv": [CHUNK_CONTENT] * 11,
        "pitch/index.rkyv": [PITCH_INDEX_CONTENT],
    }
    for blob_rel, source_parts in sources.items():
        concatenated = b"".join(source_parts)
        _write_deflated_blob(
            tmp_path,
            blob_rel,
            concatenated,
            schema_version=RKYV_DEFLATED_SCHEMA_VERSION,
            guard_from_sources=source_parts,
        )


def test_stale_blob_hash_is_reported(tmp_path: Path):
    # Arrange: furigana blob header claims the hash of DIFFERENT sources
    _sources_with_content(tmp_path, FURIGANA_CONTENT, CHUNK_CONTENT)
    _write_fresh_blobs(tmp_path)
    _write_blob(
        tmp_path / "dictionaries/JmdictFurigana.rkyv",
        RKYV_SCHEMA_VERSION,
        hashlib.sha256(b"other content").digest(),
    )

    # Act
    problems = rkyv_blob_freshness_problems(tmp_path)

    # Assert
    assert problems == [
        "dictionaries/JmdictFurigana.rkyv: stale relative to "
        "['dictionaries/JmdictFurigana.txt']"
    ]


def test_future_schema_version_is_reported(tmp_path: Path):
    # Arrange
    _sources_with_content(tmp_path, FURIGANA_CONTENT, CHUNK_CONTENT)
    _write_fresh_blobs(tmp_path)
    _write_blob(
        tmp_path / "dictionaries/JmdictFurigana.rkyv",
        RKYV_SCHEMA_VERSION + 1,
        hashlib.sha256(FURIGANA_CONTENT).digest(),
    )

    # Act
    problems = rkyv_blob_freshness_problems(tmp_path)

    # Assert
    assert len(problems) == 1
    assert "schema" in problems[0]


def test_corrupted_header_is_reported(tmp_path: Path):
    # Arrange: magic destroyed after both blobs were written fresh
    _sources_with_content(tmp_path, FURIGANA_CONTENT, CHUNK_CONTENT)
    _write_fresh_blobs(tmp_path)
    blob_path = tmp_path / "dictionaries/JmdictFurigana.rkyv"
    blob_path.write_bytes(b"XXXX" + blob_path.read_bytes()[4:])

    # Act
    problems = rkyv_blob_freshness_problems(tmp_path)

    # Assert
    assert len(problems) == 1
    assert "unreadable" in problems[0]


def test_parse_rkyv_header_rejects_short_blob(tmp_path: Path):
    blob = tmp_path / "short.rkyv"
    blob.write_bytes(b"ORFG" + b"\x00" * 8)

    with pytest.raises(ValueError):
        parse_rkyv_header(blob)


def test_rkyv_blobs_are_registered_as_versioned_files():
    for blob_path in RKYV_BLOB_SOURCES:
        assert blob_path in VERSIONED_FILES, f"{blob_path} must be deployed"


def test_missing_source_file_is_reported(tmp_path: Path):
    # Arrange: blobs are fresh, but a source chunk is gone
    _sources_with_content(tmp_path, FURIGANA_CONTENT, CHUNK_CONTENT)
    _write_fresh_blobs(tmp_path)
    (tmp_path / "dictionary/chunk_05.json").unlink()

    # Act
    problems = rkyv_blob_freshness_problems(tmp_path)

    # Assert: the raw-blob map (furigana, phrase v2) is clean — the
    # vocabulary sources moved to the deflated-rkyv generation checks
    # (uwuwu #1484), where the missing chunk fails loud.
    assert problems == []
    assert (
        "dictionary/vocabulary.rkyv: source dictionary/chunk_05.json not found"
        in deflated_rkyv_blob_freshness_problems(tmp_path)
    )


# phrase data bundle blobs (uwuwu #1451, deflated, chunk-guarded)
# ---------------------------------------------------------------------------

BUNDLE_CHUNKS: dict[str, bytes] = {
    "p0000": b'{"a": 1}',
    "p0001": b'{"b": 2}',
}
BUNDLE_JSON = json.dumps(
    {key: json.loads(value) for key, value in sorted(BUNDLE_CHUNKS.items())},
    separators=(",", ":"),
).encode()


def _bundle_problems(message: str) -> list[str]:
    """The freshness check walks every bundle — a per-bundle defect repeats
    per index (the fixture corpus deploys all PHRASE_BUNDLE_COUNT bundles)."""
    return [message.format(index=index) for index in range(PHRASE_BUNDLE_COUNT)]


def _write_bundle_corpus(tmp_path: Path) -> None:
    (tmp_path / "phrases/data").mkdir(parents=True, exist_ok=True)
    for key, content in BUNDLE_CHUNKS.items():
        (tmp_path / f"phrases/data/{key}.json").write_bytes(content)
    for index in range(PHRASE_BUNDLE_COUNT):
        (tmp_path / f"phrases/data_bundle_{index}.json").write_bytes(BUNDLE_JSON)


def _write_bundle_blob(
    tmp_path: Path,
    *,
    schema_version: int = RKYV_SCHEMA_VERSION,
    source_sha: bytes | None = None,
    guard: bytes | None = None,
    payload: bytes = BUNDLE_JSON,
    deflate: bool = True,
) -> None:
    source_sha = source_sha or hashlib.sha256(BUNDLE_JSON).digest()
    # Production wiring (review round 2): the guard binds to the source JSON
    # hex — the VERSIONED_FILES manifest path. `guard` overrides it to
    # simulate a foreign-generation blob.
    guard = (
        guard
        or hashlib.sha256(hashlib.sha256(BUNDLE_JSON).hexdigest().encode()).digest()
    )
    header = b"ORFG" + schema_version.to_bytes(4, "little") + source_sha + guard
    body = header + payload
    for index in range(PHRASE_BUNDLE_COUNT):
        blob_path = tmp_path / f"phrases/data_bundle_{index}.v3.rkyv"
        blob_path.parent.mkdir(parents=True, exist_ok=True)
        blob_path.write_bytes(zlib.compress(body, wbits=-15) if deflate else body)


def test_fresh_bundle_blob_produces_no_problems(tmp_path: Path):
    # Arrange
    _write_bundle_corpus(tmp_path)
    _write_bundle_blob(tmp_path)

    # Act
    problems = phrase_bundle_blob_freshness_problems(tmp_path)

    # Assert
    assert problems == []


def test_missing_bundle_blob_is_reported(tmp_path: Path):
    # Arrange
    _write_bundle_corpus(tmp_path)

    # Act
    problems = phrase_bundle_blob_freshness_problems(tmp_path)

    # Assert
    assert problems == _bundle_problems(
        "phrases/data_bundle_{index}.v3.rkyv: missing (run utils build-cdn-rkyv)"
    )


def test_stale_bundle_blob_hash_is_reported(tmp_path: Path):
    # Arrange: bundle 0's source changed after the blob was built
    _write_bundle_corpus(tmp_path)
    _write_bundle_blob(tmp_path)
    (tmp_path / "phrases/data_bundle_0.json").write_bytes(BUNDLE_JSON + b" ")

    # Act
    problems = phrase_bundle_blob_freshness_problems(tmp_path)

    # Assert
    assert problems == [
        "phrases/data_bundle_0.v3.rkyv: stale relative to "
        "['phrases/data_bundle_0.json']"
    ]


def test_bundle_blob_guard_mismatch_is_reported(tmp_path: Path):
    # Arrange: a blob whose guard binds to a foreign generation (deploy
    # window / stale build) — the source hash moved on.
    _write_bundle_corpus(tmp_path)
    foreign_guard = hashlib.sha256(b"older generation").digest()
    _write_bundle_blob(tmp_path, guard=foreign_guard)

    # Act
    problems = phrase_bundle_blob_freshness_problems(tmp_path)

    # Assert
    assert problems == _bundle_problems(
        "phrases/data_bundle_{index}.v3.rkyv: manifest_guard mismatch against the source hashes"
    )


def test_bundle_blob_not_deflated_is_reported(tmp_path: Path):
    # Arrange
    _write_bundle_corpus(tmp_path)
    _write_bundle_blob(tmp_path, deflate=False)

    # Act
    problems = phrase_bundle_blob_freshness_problems(tmp_path)

    # Assert
    assert problems, "raw header bytes must fail the inflate check"


def test_bundle_blobs_are_registered_as_versioned_files():
    for index in range(PHRASE_BUNDLE_COUNT):
        assert f"phrases/data_bundle_{index}.v3.rkyv" in VERSIONED_FILES


# deflated blobs for the #1484 families: vocabulary/pitch (deflated-rkyv
# generation) and grammar/kanji/radicals/components (deflated-JSON)
# ---------------------------------------------------------------------------


def _write_deflated_blob(
    tmp_path: Path,
    blob_rel: str,
    source_bytes: bytes,
    *,
    schema_version: int,
    source_sha: bytes | None = None,
    guard: bytes | None = None,
    guard_from_sources: list[bytes] | None = None,
    payload: bytes | None = None,
    deflate: bool = True,
) -> None:
    """Write one deflated blob in the builder's wire format. The guard
    binds to the source hex hashes: single source → sha256(hex(source)),
    multi-source → sha256(concat of per-file hexes, path order) — the same
    derivation as the builder and cdn_blob::manifest_guard_from_hex_hashes.
    `guard` overrides it to simulate a foreign-generation blob."""
    source_sha = source_sha or hashlib.sha256(source_bytes).digest()
    if guard is None:
        if guard_from_sources is not None:
            hexes = [hashlib.sha256(part).hexdigest() for part in guard_from_sources]
            guard = hashlib.sha256("".join(hexes).encode()).digest()
        else:
            guard = hashlib.sha256(
                hashlib.sha256(source_bytes).hexdigest().encode()
            ).digest()
    header = b"ORFG" + schema_version.to_bytes(4, "little") + source_sha + guard
    body = header + (payload if payload is not None else source_bytes)
    blob_path = tmp_path / blob_rel
    blob_path.parent.mkdir(parents=True, exist_ok=True)
    blob_path.write_bytes(zlib.compress(body, wbits=-15) if deflate else body)


def test_deflated_rkyv_generation_fresh_blob_produces_no_problems(tmp_path: Path):
    # Arrange: sources on disk + a schema-3 deflated blob per
    # DEFLATED_RKYV_BLOB_SOURCES (vocabulary: 11 chunks concatenated, the
    # guard over the per-file hex hashes; pitch: single JSON source).
    for blob_rel, source_paths in DEFLATED_RKYV_BLOB_SOURCES.items():
        sources = []
        for source_rel in source_paths:
            (tmp_path / source_rel).parent.mkdir(parents=True, exist_ok=True)
            content = f'{{"src": "{source_rel}"}}'.encode()
            (tmp_path / source_rel).write_bytes(content)
            sources.append(content)
        concatenated = b"".join(sources)
        _write_deflated_blob(
            tmp_path,
            blob_rel,
            concatenated,
            schema_version=RKYV_DEFLATED_SCHEMA_VERSION,
            guard_from_sources=sources,
        )

    # Act
    problems = deflated_rkyv_blob_freshness_problems(tmp_path)

    # Assert
    assert problems == []


def test_vocabulary_blob_of_the_global_schema_is_reported_stale(tmp_path: Path):
    # Arrange: a raw schema-2 vocabulary blob — the pre-#1484 wire format a
    # fresh deploy must never ship next to the deflated-rkyv builder.
    for blob_rel, source_paths in DEFLATED_RKYV_BLOB_SOURCES.items():
        sources = []
        for source_rel in source_paths:
            (tmp_path / source_rel).parent.mkdir(parents=True, exist_ok=True)
            content = f'{{"src": "{source_rel}"}}'.encode()
            (tmp_path / source_rel).write_bytes(content)
            sources.append(content)
        concatenated = b"".join(sources)
        _write_deflated_blob(
            tmp_path,
            blob_rel,
            concatenated,
            schema_version=RKYV_SCHEMA_VERSION,
        )

    # Act
    problems = deflated_rkyv_blob_freshness_problems(tmp_path)

    # Assert
    assert len(problems) == len(DEFLATED_RKYV_BLOB_SOURCES)
    assert all("schema" in problem for problem in problems)


def test_deflated_json_blobs_fresh_corpus_produces_no_problems(tmp_path: Path):
    # Arrange
    for blob_rel, source_rel in DEFLATED_JSON_BLOB_SOURCES.items():
        (tmp_path / source_rel).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / source_rel).write_bytes(b'{"k": "v"}')
        _write_deflated_blob(
            tmp_path,
            blob_rel,
            b'{"k": "v"}',
            schema_version=RKYV_SCHEMA_VERSION,
        )

    # Act
    problems = deflated_json_blob_freshness_problems(tmp_path)

    # Assert
    assert problems == []


def test_deflated_json_blob_guard_mismatch_is_reported(tmp_path: Path):
    # Arrange
    for blob_rel, source_rel in DEFLATED_JSON_BLOB_SOURCES.items():
        (tmp_path / source_rel).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / source_rel).write_bytes(b'{"k": "v"}')
        _write_deflated_blob(
            tmp_path,
            blob_rel,
            b'{"k": "v"}',
            schema_version=RKYV_SCHEMA_VERSION,
            guard=hashlib.sha256(b"foreign generation").digest(),
        )

    # Act
    problems = deflated_json_blob_freshness_problems(tmp_path)

    # Assert
    assert len(problems) == len(DEFLATED_JSON_BLOB_SOURCES)
    assert all("manifest_guard mismatch" in problem for problem in problems)


def test_deflated_json_blob_missing_source_is_reported(tmp_path: Path):
    # Arrange: blob present, source missing — the derivation cannot be
    # verified, the deploy must fail loud.
    for blob_rel, source_rel in DEFLATED_JSON_BLOB_SOURCES.items():
        _write_deflated_blob(
            tmp_path,
            blob_rel,
            b'{"k": "v"}',
            schema_version=RKYV_SCHEMA_VERSION,
        )

    # Act
    problems = deflated_json_blob_freshness_problems(tmp_path)

    # Assert
    assert len(problems) == len(DEFLATED_JSON_BLOB_SOURCES)
    assert all("source" in problem and "not found" in problem for problem in problems)


def test_deflated_json_blobs_are_registered_as_versioned_files():
    for blob_rel in DEFLATED_JSON_BLOB_SOURCES:
        assert blob_rel in VERSIONED_FILES
    for blob_rel in DEFLATED_RKYV_BLOB_SOURCES:
        assert blob_rel in VERSIONED_FILES


class TestGenerateKanjiArtManifest:
    """#540: the manifest must list exactly the single-kanji SVG stems per
    kind, sorted, so clients can filter doomed 404 art requests."""

    def test_lists_single_kanji_stems_sorted_per_kind(self, tmp_path):
        from deploy_cdn import generate_kanji_art_manifest

        frames = tmp_path / "kanji_frames"
        animations = tmp_path / "kanji_animations"
        frames.mkdir()
        animations.mkdir()
        (frames / "本.svg").write_text("x", encoding="utf-8")
        (frames / "日.svg").write_text("x", encoding="utf-8")
        (frames / "日語.svg").write_text("x", encoding="utf-8")  # multi-char: filtered
        (animations / "日.svg").write_text("x", encoding="utf-8")

        generate_kanji_art_manifest(tmp_path)

        manifest = json.loads(
            (tmp_path / "kanji_art_manifest.json").read_text(encoding="utf-8")
        )
        assert manifest == {"frames": ["日", "本"], "animations": ["日"]}

    def test_empty_directories_produce_empty_lists(self, tmp_path):
        from deploy_cdn import generate_kanji_art_manifest

        (tmp_path / "kanji_frames").mkdir()
        (tmp_path / "kanji_animations").mkdir()

        generate_kanji_art_manifest(tmp_path)

        manifest = json.loads(
            (tmp_path / "kanji_art_manifest.json").read_text(encoding="utf-8")
        )
        assert manifest == {"frames": [], "animations": []}


class TestAssertKanjiArtPlausible:
    """The client self-heal (is_plausible_svg) rejects any 200 art body
    that does not start with '<svg' — including XML prologs. The deploy
    must fail loudly instead of shipping such a file to immutable CDN
    objects."""

    def test_passes_for_svg_prolog_with_whitespace_and_bom(self, tmp_path):
        from deploy_cdn import assert_kanji_art_plausible

        animations = tmp_path / "kanji_animations"
        animations.mkdir()
        (animations / "日.svg").write_text('<svg xmlns="x"/>', encoding="utf-8")
        frames = tmp_path / "kanji_frames"
        frames.mkdir()
        (frames / "本.svg").write_bytes(b'\xef\xbb\xbf  <svg xmlns="x"/>')

        assert_kanji_art_plausible(tmp_path)  # must not raise

    def test_fails_on_xml_prolog(self, tmp_path):
        import pytest

        from deploy_cdn import assert_kanji_art_plausible

        art = tmp_path / "kanji_animations"
        art.mkdir()
        (art / "日.svg").write_text(
            '<?xml version="1.0"?><svg xmlns="x"/>', encoding="utf-8"
        )

        with pytest.raises(SystemExit):
            assert_kanji_art_plausible(tmp_path)

    def test_fails_on_html_error_body(self, tmp_path):
        import pytest

        from deploy_cdn import assert_kanji_art_plausible

        art = tmp_path / "kanji_animations"
        art.mkdir()
        (art / "日.svg").write_text("<html>502</html>", encoding="utf-8")

        with pytest.raises(SystemExit):
            assert_kanji_art_plausible(tmp_path)

    def test_skips_missing_art_directories(self, tmp_path):
        from deploy_cdn import assert_kanji_art_plausible

        assert_kanji_art_plausible(tmp_path)  # no art dirs at all — no-op


# ---------------------------------------------------------------------------
# sync_directories — per-dir size-only change detection (#551)
# ---------------------------------------------------------------------------


def test_sync_directories_size_only_for_truly_static_dirs(tmp_path, monkeypatch):
    """Immutable sync dirs compare by size only; release-updated keep mtime.

    The #551 regression: a git branch switch bulk-refreshes local mtimes, and
    the mtime rule then re-uploads 100k+ unchanged audio files on every
    deploy. Truly-static dirs (immutable cache tier) must trust byte size.
    """
    import deploy_cdn

    # One static and one release-updated dir, both present locally.
    static_dir = tmp_path / "phrases" / "audio"
    static_dir.mkdir(parents=True)
    release_dir = tmp_path / "well_known_set" / "minna_n5"
    release_dir.mkdir(parents=True)
    (static_dir / "a.opus").write_bytes(b"x")
    (release_dir / "set.json").write_text("{}", encoding="utf-8")

    received: list[tuple[str, bool]] = []

    def fake_sync(
        local_dir,
        prefix,
        cache_control,
        dry_run,
        ignore_mtime=False,
        force=False,
        exclude_prefixes=None,
    ):
        received.append((prefix, ignore_mtime))

    monkeypatch.setattr(deploy_cdn._cdn_s3, "sync_directory", fake_sync)

    deploy_cdn.sync_directories(tmp_path, dry_run=False, ignore_mtime=False)

    by_prefix = dict(received)
    assert by_prefix["phrases/audio"] is True  # static: size-only
    assert by_prefix["well_known_set/minna_n5"] is False  # release: keep mtime


def test_sync_directories_ignore_mtime_flag_covers_release_and_static(
    tmp_path, monkeypatch
):
    """``--ignore-mtime`` overrides the mtime rule in every directory."""
    import deploy_cdn

    static_dir = tmp_path / "fonts"
    static_dir.mkdir()
    (static_dir / "f.woff2").write_bytes(b"x")
    release_dir = tmp_path / "well_known_set" / "minna_n5"
    release_dir.mkdir(parents=True)
    (release_dir / "set.json").write_text("{}", encoding="utf-8")

    received: list[tuple[str, bool]] = []

    def fake_sync(
        local_dir,
        prefix,
        cache_control,
        dry_run,
        ignore_mtime=False,
        force=False,
        exclude_prefixes=None,
    ):
        received.append((prefix, ignore_mtime))

    monkeypatch.setattr(deploy_cdn._cdn_s3, "sync_directory", fake_sync)

    deploy_cdn.sync_directories(tmp_path, dry_run=False, ignore_mtime=True)

    by_prefix = dict(received)
    assert by_prefix["well_known_set/minna_n5"] is True
    assert by_prefix["fonts"] is True


def test_sync_directories_force_bypasses_diff_for_all_dirs(tmp_path, monkeypatch):
    """``--force`` re-uploads every sync-dir file — the recovery path when a
    size-only directory receives a same-size content edit. Both static and
    release dirs are covered so a future narrowing of force to size-only
    dirs cannot slip through."""
    import deploy_cdn

    static_dir = tmp_path / "fonts"
    static_dir.mkdir()
    (static_dir / "f.woff2").write_bytes(b"x")
    release_dir = tmp_path / "well_known_set" / "minna_n5"
    release_dir.mkdir(parents=True)
    (release_dir / "set.json").write_text("{}", encoding="utf-8")

    received: list[tuple[str, bool]] = []

    def fake_sync(
        local_dir,
        prefix,
        cache_control,
        dry_run,
        ignore_mtime=False,
        force=False,
        exclude_prefixes=None,
    ):
        received.append((prefix, force))

    monkeypatch.setattr(deploy_cdn._cdn_s3, "sync_directory", fake_sync)

    deploy_cdn.sync_directories(tmp_path, dry_run=False, force=True)

    by_prefix = dict(received)
    assert by_prefix["fonts"] is True
    assert by_prefix["well_known_set/minna_n5"] is True


def test_size_only_sync_dirs_are_immutable_tier():
    """Two-way coupling guard between sync mode and cache policy.

    Forward: every size-only dir must be in SYNC_DIRS and map to the
    immutable Cache-Control tier. Reverse: every immutable-tier SYNC_DIR
    must be size-only — otherwise a new static directory added to SYNC_DIRS
    and _cdn_cache but forgotten in SIZE_ONLY_SYNC_DIRS silently
    re-introduces the #551 mtime-skew re-upload for that directory.
    """
    from _cdn_cache import IMMUTABLE, cache_control_for

    from deploy_cdn import SIZE_ONLY_SYNC_DIRS, SYNC_DIRS

    assert SIZE_ONLY_SYNC_DIRS, "static set must not be empty"
    for dir_name in SIZE_ONLY_SYNC_DIRS:
        assert dir_name in SYNC_DIRS, dir_name
        assert cache_control_for(dir_name + "/") == IMMUTABLE, dir_name

    for dir_name in SYNC_DIRS:
        if cache_control_for(dir_name + "/") == IMMUTABLE:
            assert dir_name in SIZE_ONLY_SYNC_DIRS, dir_name


# ---------------------------------------------------------------------------
# collect_versioned_files — SYNC_DIRS families manifest-tracked (task
# 20261110215209-fv4ng39): example chunks and individual well-known sets
# have plain cache-first fetches (no ?v=, no purge helpers), so the
# manifest hash diff is their only freshness mechanism.
# ---------------------------------------------------------------------------


def _write_cdn_skeleton(cdn_dir: Path) -> None:
    """Minimal cdn/ tree with one file per dynamic family."""
    chunks = cdn_dir / "examples" / "data"
    chunks.mkdir(parents=True)
    (chunks / "s0001.json").write_text("[]", encoding="utf-8")
    (chunks / "s0002.json").write_text("[]", encoding="utf-8")
    sets = cdn_dir / "well_known_set" / "duolingo" / "N3"
    sets.mkdir(parents=True)
    (sets / "duolingo_n3_1.json").write_text("{}", encoding="utf-8")


def test_collect_versioned_files_includes_dynamic_families(tmp_path: Path):
    _write_cdn_skeleton(tmp_path)

    collected = collect_versioned_files(tmp_path)

    assert "examples/data/s0001.json" in collected
    assert "examples/data/s0002.json" in collected
    assert "well_known_set/duolingo/N3/duolingo_n3_1.json" in collected


def test_collect_versioned_files_dedupes_explicit_entries(tmp_path: Path):
    """Explicit VERSIONED_FILES paths under the walk roots stay single-entry."""
    _write_cdn_skeleton(tmp_path)
    (tmp_path / "well_known_set" / "jlpt_n5.json").write_text("{}", encoding="utf-8")
    (tmp_path / "examples" / "index.json").write_text("{}", encoding="utf-8")

    collected = collect_versioned_files(tmp_path)

    assert collected.count("well_known_set/jlpt_n5.json") == 1
    assert collected.count("examples/index.json") == 1


def test_collect_versioned_files_without_dynamic_dirs_is_exact(tmp_path: Path):
    """A cdn/ tree without the dynamic families yields exactly the static list."""
    collected = collect_versioned_files(tmp_path)

    assert collected == VERSIONED_FILES


def test_collect_versioned_files_ignores_non_json_and_audio(tmp_path: Path):
    _write_cdn_skeleton(tmp_path)
    (tmp_path / "examples" / "audio").mkdir()
    (tmp_path / "examples" / "audio" / "000001.opus").write_bytes(b"x")
    (tmp_path / "examples" / "data" / "notes.txt").write_text("x", encoding="utf-8")
    (tmp_path / "examples" / "data" / "s9.json").write_text("[]", encoding="utf-8")
    (tmp_path / "well_known_set" / "README.md").write_text("x", encoding="utf-8")

    collected = collect_versioned_files(tmp_path)

    assert "examples/data/notes.txt" not in collected
    assert "examples/data/s9.json" not in collected
    assert not any(p.startswith("examples/audio/") for p in collected)
    assert not any(
        p.endswith(".md") and p.startswith("well_known_set/") for p in collected
    )


def test_generate_manifest_hashes_dynamic_families(tmp_path: Path):
    _write_cdn_skeleton(tmp_path)

    manifest = generate_manifest(tmp_path)

    files = manifest["files"]
    assert isinstance(files, dict)
    for path in (
        "examples/data/s0001.json",
        "examples/data/s0002.json",
        "well_known_set/duolingo/N3/duolingo_n3_1.json",
    ):
        assert files[path] == sha256_hex(tmp_path / path)


def test_dynamic_family_paths_keep_release_updated_tier():
    """Family files must stay on the release-updated tier, file-level.

    Freshness works as manifest-hash invalidation followed by a plain
    refetch; a drifted-to-immutable refetch would stick in the CDN edge
    for a year — the #182 poisoning class. EXPECTED_SYNC_DIR_POLICY
    pins the catalog tier; this pins the file-level lookup the upload
    actually passes as CacheControl, for dynamic paths, explicit
    VERSIONED_FILES entries under the walk roots, and the neighbouring
    immutable audio dir that must not bleed into data/.
    """
    from _cdn_cache import IMMUTABLE, RELEASE_UPDATED, cache_control_for

    family_files = [
        "examples/data/s0000.json",
        "examples/data/s0022.json",
        "well_known_set/duolingo/n3/duolingo_en_n3_1.json",
        "well_known_set/migii/n1/migii_jlpt_n1_1.json",
        "well_known_set/jlpt_n5.json",
        "well_known_set/irodori_cando.json",
        "well_known_set/well_known_types_meta.json",
    ]
    for path in family_files:
        assert cache_control_for(path) == RELEASE_UPDATED, path

    # Tier agreement between the catalog entry (sync upload) and the file
    # (versioned/manifest upload) for one and the same path.
    for dir_name in ("examples/", "well_known_set/duolingo/"):
        assert cache_control_for(dir_name) == RELEASE_UPDATED

    # The immutable sibling stays immutable: audio files are not tracked,
    # and the test must notice if the rules ever bleed across the family.
    assert cache_control_for("examples/audio/000001.opus") == IMMUTABLE


# ---------------------------------------------------------------------------
# Multi-origin gate (uwuwu #423): classification, --expect-only, preflight
# ---------------------------------------------------------------------------


def test_classify_changed_paths_new_and_modified():
    local = {"files": {"a.json": "same", "b.json": "local", "c.json": "new"}}
    remote = {"files": {"a.json": "same", "b.json": "remote"}}

    new, modified = classify_changed_paths(local, remote)

    assert new == ["c.json"]
    assert modified == ["b.json"]


def test_classify_changed_paths_remote_none_all_new():
    local = {"files": {"a.json": "x"}}

    new, modified = classify_changed_paths(local, None)

    assert new == ["a.json"]
    assert modified == []


def test_classify_force_unchanged_is_not_modified_but_in_scope():
    # Under --force every local file is "changed", so the scope check sees
    # the whole corpus — but an unchanged file is not MODIFIED for the
    # warning classification.
    local = {"files": {"dictionary/kanji.json": "same", "grammar/g.json": "new"}}
    remote = {"files": {"dictionary/kanji.json": "same", "grammar/g.json": "old"}}

    _new, modified = classify_changed_paths(local, remote)
    changed, _unchanged = compute_files_to_upload(local, remote, force=True)

    assert modified == ["grammar/g.json"]
    assert expect_only_violations(changed, ["grammar/"]) == ["dictionary/kanji.json"]


def test_multi_origin_warning_block_names_modified_paths(capsys):
    print_multi_origin_warning(["dictionary/kanji.json"])

    err = capsys.readouterr().err
    assert "прод может быть новее локального корпуса (multi-origin)" in err
    assert "dictionary/kanji.json" in err
    assert "подтверди направление" in err


def test_multi_origin_warning_silent_without_modified(capsys):
    print_multi_origin_warning([])

    assert capsys.readouterr().err == ""


@pytest.mark.parametrize(
    "raw,expected",
    [
        (["dictionary/"], ["dictionary"]),
        (["./dictionary/"], ["dictionary"]),
        (["dictionary/kanji.json"], ["dictionary/kanji.json"]),
        ([], []),
        (None, []),
    ],
)
def test_normalize_expect_only_ok(raw, expected):
    assert normalize_expect_only_prefixes(raw) == expected


@pytest.mark.parametrize(
    "raw",
    [
        [""],
        ["."],
        ["./"],
        ["/abs/path"],
        ["a/../b"],
        [".."],
        ["a//b"],
        ["a/./b"],
        ["a\\b"],
    ],
)
def test_normalize_expect_only_fail_closed(raw):
    with pytest.raises(ValueError):
        normalize_expect_only_prefixes(raw)


def test_expect_only_violations_segment_boundary():
    prefixes = ["dictionary/"]
    assert expect_only_violations(["dictionary/kanji.json"], prefixes) == []
    assert expect_only_violations(["dictionary"], prefixes) == []
    # Prefix must end on a segment boundary: dictionary2 is outside.
    assert expect_only_violations(["dictionary2/x.json"], prefixes) == [
        "dictionary2/x.json"
    ]
    # NEW paths outside scope violate too.
    assert expect_only_violations(["grammar/g.json"], prefixes) == ["grammar/g.json"]


def test_enforce_expect_only_exits_1(capsys):
    with pytest.raises(SystemExit) as excinfo:
        enforce_expect_only(["grammar/g.json"], ["dictionary"], "versioned")

    assert excinfo.value.code == 1
    assert "grammar/g.json" in capsys.readouterr().err


def test_enforce_expect_only_passes_in_scope():
    enforce_expect_only(["dictionary/kanji.json"], ["dictionary"], "versioned")
    enforce_expect_only([], ["dictionary"], "versioned")
    enforce_expect_only(["anything/x.json"], [], "versioned")


def _gate_tmp_corpus(tmp_path: Path) -> None:
    """Sync dirs for preflight tests: one versioned∩sync overlap file, one
    mtime-mode family, one size-only family."""
    overlap = tmp_path / "examples" / "data" / "s0001.json"
    overlap.parent.mkdir(parents=True)
    overlap.write_text("[]", encoding="utf-8")
    precomputed = tmp_path / "phrases" / "precomputed" / "x.bin"
    precomputed.parent.mkdir(parents=True)
    precomputed.write_bytes(b"abc")
    font = tmp_path / "fonts" / "f.woff2"
    font.parent.mkdir()
    font.write_bytes(b"data")


def _gate_remote_map() -> dict[str, dict[str, object]]:
    from _cdn_s3 import RemoteObject

    return {
        # overlap file missing remotely -> new-key plan entry
        "examples": {},
        # same size, ancient remote -> same-size-newer-mtime signature
        "phrases/precomputed": {"phrases/precomputed/x.bin": RemoteObject(3, 0.0)},
        # size-only family: same size -> skipped, signature inapplicable
        "fonts": {"fonts/f.woff2": RemoteObject(4, 0.0)},
    }


def test_build_sync_plans_summary_and_unified_dedup(tmp_path, monkeypatch, capsys):
    import deploy_cdn
    from _cdn_s3 import SYNC_REASON_SAME_SIZE_NEWER_MTIME

    _gate_tmp_corpus(tmp_path)
    remote_map = _gate_remote_map()
    monkeypatch.setattr(
        deploy_cdn._cdn_s3, "list_remote_objects", lambda p: remote_map.get(p, {})
    )

    plans = build_sync_plans(tmp_path, ignore_mtime=False, force=False)

    assert plans["phrases/precomputed"].plan.entries[0].reason == (
        SYNC_REASON_SAME_SIZE_NEWER_MTIME
    )
    assert plans["fonts"].size_only is True
    assert plans["fonts"].plan.entries == ()  # size-only skip, no signature

    unified = unified_deploy_keys(["examples/data/s0001.json"], plans)
    # versioned ∩ sync overlap counted once, no duplicates
    assert unified == {"examples/data/s0001.json", "phrases/precomputed/x.bin"}

    print_sync_preflight_summary(plans)
    out = capsys.readouterr().out
    assert "phrases/precomputed" in out
    assert "same-size-newer-mtime=1" in out
    fonts_line = next(line for line in out.splitlines() if "fonts/" in line)
    assert "size-only" in fonts_line
    assert "сигнатура отстающего сида" in fonts_line


def test_sync_directories_with_plans_passes_plan_and_uploaded_keys(
    tmp_path, monkeypatch
):
    import deploy_cdn

    _gate_tmp_corpus(tmp_path)
    remote_map = _gate_remote_map()
    monkeypatch.setattr(
        deploy_cdn._cdn_s3, "list_remote_objects", lambda p: remote_map.get(p, {})
    )
    plans = build_sync_plans(tmp_path, ignore_mtime=False, force=False)

    received: list[tuple[tuple, dict]] = []

    def fake_sync(*args, **kwargs):
        received.append((args, kwargs))

    monkeypatch.setattr(deploy_cdn._cdn_s3, "sync_directory", fake_sync)

    deploy_cdn.sync_directories(
        tmp_path,
        dry_run=False,
        ignore_mtime=False,
        plans=plans,
        uploaded_keys={"examples/data/s0001.json"},
    )

    assert received
    assert all("plan" in kwargs for _args, kwargs in received)
    assert all(
        kwargs["exclude_keys"] == frozenset({"examples/data/s0001.json"})
        for _args, kwargs in received
    )


class _MainGateRig:
    """Mocks for running deploy_cdn.main() offline (uwuwu #423 gate tests)."""

    def __init__(self, tmp_path, monkeypatch, local_files, remote_files):
        import deploy_cdn

        self.uploads: list[str] = []
        self.sync_calls: list[tuple[tuple, dict]] = []
        self.list_calls: list[str] = []

        _gate_tmp_corpus(tmp_path)
        monkeypatch.setattr(deploy_cdn._cdn_corpus, "corpus_dir", lambda: tmp_path)
        monkeypatch.setattr(
            deploy_cdn,
            "generate_manifest",
            lambda cdn_dir: {"version": 1, "files": dict(local_files)},
        )
        monkeypatch.setattr(
            deploy_cdn._cdn_s3,
            "download_remote_manifest",
            lambda dry_run: (
                None if remote_files is None else {"files": dict(remote_files)}
            ),
        )
        monkeypatch.setattr(deploy_cdn, "regenerate_rkyv_blobs", lambda root: None)
        monkeypatch.setattr(
            deploy_cdn, "regenerate_precompute_blobs", lambda root: None
        )
        monkeypatch.setattr(deploy_cdn, "assert_rkyv_blobs_fresh", lambda cdn: None)
        monkeypatch.setattr(
            deploy_cdn.subprocess,
            "run",
            lambda *a, **k: subprocess.CompletedProcess(
                a[0] if a else [], 0, stdout="", stderr=""
            ),
        )

        def fake_upload(local_path, key, cache_control, dry_run):
            self.uploads.append(key)

        def fake_sync(*args, **kwargs):
            self.sync_calls.append((args, kwargs))

        def fake_list(prefix):
            self.list_calls.append(prefix)
            return _gate_remote_map().get(prefix, {})

        monkeypatch.setattr(deploy_cdn._cdn_s3, "upload_file", fake_upload)
        monkeypatch.setattr(deploy_cdn._cdn_s3, "sync_directory", fake_sync)
        monkeypatch.setattr(deploy_cdn._cdn_s3, "list_remote_objects", fake_list)


def test_main_gate_versioned_violation_exits_before_any_upload(tmp_path, monkeypatch):
    import deploy_cdn

    rig = _MainGateRig(
        tmp_path,
        monkeypatch,
        local_files={
            "dictionary/kanji.json": "local",
            "grammar/grammar_v3.json": "same",
        },
        remote_files={
            "dictionary/kanji.json": "remote-other",
            "grammar/grammar_v3.json": "same",
        },
    )
    monkeypatch.setattr(sys, "argv", ["deploy_cdn.py", "--expect-only", "grammar/"])

    with pytest.raises(SystemExit) as excinfo:
        deploy_cdn.main()

    assert excinfo.value.code == 1
    assert rig.uploads == []
    assert rig.sync_calls == []
    assert rig.list_calls == []  # fast check fails before sync listing


def test_main_gate_sync_violation_exits_before_any_upload(tmp_path, monkeypatch):
    import deploy_cdn

    rig = _MainGateRig(
        tmp_path,
        monkeypatch,
        local_files={"dictionary/kanji.json": "same"},
        remote_files={"dictionary/kanji.json": "same"},
    )
    monkeypatch.setattr(sys, "argv", ["deploy_cdn.py", "--expect-only", "dictionary/"])

    with pytest.raises(SystemExit) as excinfo:
        deploy_cdn.main()

    assert excinfo.value.code == 1
    assert rig.uploads == []
    assert rig.sync_calls == []
    # preflight ran (listing happened exactly once per present family, in
    # SYNC_DIRS order), refusal came from the unified check
    assert rig.list_calls == ["examples", "phrases/precomputed", "fonts"]


def test_main_gate_success_lists_remote_once_per_family(tmp_path, monkeypatch):
    import deploy_cdn

    rig = _MainGateRig(
        tmp_path,
        monkeypatch,
        local_files={"dictionary/kanji.json": "newhash"},
        remote_files={"dictionary/kanji.json": "oldhash"},
    )
    monkeypatch.setattr(
        sys,
        "argv",
        [
            "deploy_cdn.py",
            "--expect-only",
            "dictionary/",
            "--expect-only",
            "phrases/precomputed/",
            "--expect-only",
            "examples/",
        ],
    )

    deploy_cdn.main()

    assert "dictionary/kanji.json" in rig.uploads
    assert "manifest.json" in rig.uploads
    assert len(rig.sync_calls) == len(rig.list_calls)
    assert len(rig.list_calls) == len(set(rig.list_calls))  # listed once each
    for _args, kwargs in rig.sync_calls:
        assert "plan" in kwargs  # Step 5 executes the prebuilt plan
        assert kwargs["exclude_keys"] == frozenset({"dictionary/kanji.json"})


def test_main_gate_dry_run_line_and_no_listing(tmp_path, monkeypatch, capsys):
    import deploy_cdn

    rig = _MainGateRig(
        tmp_path,
        monkeypatch,
        local_files={"dictionary/kanji.json": "local"},
        remote_files=None,
    )
    monkeypatch.setattr(sys, "argv", ["deploy_cdn.py", "--dry-run"])

    deploy_cdn.main()

    out = capsys.readouterr().out
    assert "гейт отключён в dry-run" in out
    assert rig.list_calls == []


def test_main_force_all_with_expect_only_refused_before_dispatch(
    tmp_path, monkeypatch, capsys
):
    import deploy_cdn

    called: list[bool] = []
    monkeypatch.setattr(
        deploy_cdn, "_force_all_deploy", lambda dry: called.append(True)
    )
    monkeypatch.setattr(
        sys,
        "argv",
        ["deploy_cdn.py", "--force-all", "--expect-only", "dictionary/"],
    )

    with pytest.raises(SystemExit) as excinfo:
        deploy_cdn.main()

    assert excinfo.value.code == 1
    assert called == []
    assert "--force-all" in capsys.readouterr().err


def test_main_verify_remote_conflict_names_expect_only(monkeypatch, capsys):
    import deploy_cdn

    monkeypatch.setattr(deploy_cdn._cdn_verify, "get_cdn_base_url", lambda: None)
    monkeypatch.setattr(
        sys, "argv", ["deploy_cdn.py", "--verify-remote", "--expect-only", "x/"]
    )

    with pytest.raises(SystemExit):
        deploy_cdn.main()

    assert "--expect-only" in capsys.readouterr().err


def test_main_gate_force_suppresses_warning_and_scopes_all_local_files(
    tmp_path, monkeypatch, capsys
):
    import deploy_cdn

    # dictionary/kanji.json is genuinely MODIFIED (hash differs from
    # remote), so the UC-1 block would fire if --force did not suppress it;
    # grammar/grammar_v3.json is hash-identical yet still in the --force
    # changed set, so a narrow --expect-only scope must still refuse.
    rig = _MainGateRig(
        tmp_path,
        monkeypatch,
        local_files={
            "dictionary/kanji.json": "localhash",
            "grammar/grammar_v3.json": "same",
        },
        remote_files={
            "dictionary/kanji.json": "remotehash",
            "grammar/grammar_v3.json": "same",
        },
    )
    monkeypatch.setattr(
        sys,
        "argv",
        ["deploy_cdn.py", "--force", "--expect-only", "dictionary/"],
    )

    with pytest.raises(SystemExit) as excinfo:
        deploy_cdn.main()

    assert excinfo.value.code == 1
    assert rig.uploads == []
    assert rig.sync_calls == []
    assert rig.list_calls == []  # fast check fails before sync listing
    err = capsys.readouterr().err
    assert "оператор явно приказал force" in err
    assert "MODIFIED" not in err  # block suppressed despite a real MODIFIED path
    assert "прод может быть новее" not in err
    assert "grammar/grammar_v3.json" in err  # the out-of-scope unchanged file


def test_main_gate_warning_names_modified_before_first_upload(
    tmp_path, monkeypatch, capsys
):
    import deploy_cdn

    rig = _MainGateRig(
        tmp_path,
        monkeypatch,
        local_files={"dictionary/kanji.json": "newhash"},
        remote_files={"dictionary/kanji.json": "oldhash"},
    )
    seen: list[tuple[int, list[str]]] = []
    original = deploy_cdn.print_multi_origin_warning

    def recording_warning(modified):
        seen.append((len(rig.uploads), list(modified)))
        return original(modified)

    monkeypatch.setattr(deploy_cdn, "print_multi_origin_warning", recording_warning)
    monkeypatch.setattr(
        sys,
        "argv",
        [
            "deploy_cdn.py",
            "--expect-only",
            "dictionary/",
            "--expect-only",
            "phrases/precomputed/",
            "--expect-only",
            "examples/",
        ],
    )

    deploy_cdn.main()

    # UC-1: the block fires exactly once, naming the MODIFIED path, and at
    # that moment nothing has been uploaded yet.
    assert seen == [(0, ["dictionary/kanji.json"])]
    assert "dictionary/kanji.json" in rig.uploads
    assert "Sync preflight" in capsys.readouterr().out


# ---------------------------------------------------------------------------
# Targeted mode (--paths, uwuwu #2509)
# ---------------------------------------------------------------------------


@pytest.mark.parametrize(
    "raw,expected",
    [
        (["fonts/"], ["fonts"]),
        (["./fonts/f.woff2"], ["fonts/f.woff2"]),
        (["pitch/audio/"], ["pitch/audio"]),
        ([], []),
        (None, []),
    ],
)
def test_normalize_paths_ok(raw, expected):
    assert normalize_paths_prefixes(raw) == expected


@pytest.mark.parametrize(
    "raw",
    [
        [""],
        ["."],
        ["./"],
        ["/abs/path"],
        ["a/../b"],
        [".."],
        ["a//b"],
        ["a/./b"],
        ["a\\b"],
    ],
)
def test_normalize_paths_fail_closed(raw):
    with pytest.raises(ValueError):
        normalize_paths_prefixes(raw)


@pytest.mark.parametrize(
    "raw",
    [["fonts/*.woff2"], ["fonts/f?.woff2"], ["fonts/[ab].woff2"], ["*"]],
)
def test_normalize_paths_refuses_glob_with_hint(raw):
    with pytest.raises(ValueError) as excinfo:
        normalize_paths_prefixes(raw)

    message = str(excinfo.value)
    assert "--paths" in message
    assert "glob" in message


def test_normalize_expect_only_error_wording_unchanged():
    with pytest.raises(ValueError) as excinfo:
        normalize_expect_only_prefixes([""])

    assert str(excinfo.value) == "invalid --expect-only prefix: ''"


def test_targeted_allowlist_is_size_only_plus_pitch_audio():
    assert TARGETED_SYNC_DIRS == {
        "examples/audio",
        "counters/audio",
        "fonts",
        "kanji_animations",
        "kanji_frames",
        "ndlocr",
        "phrases/audio",
        "whisper",
        "pitch/audio",
    }


def test_targeted_allowed_dirs_intersection():
    assert targeted_allowed_dirs(["fonts/"]) == ["fonts"]
    assert targeted_allowed_dirs(["pitch/audio/x.opus"]) == ["pitch/audio"]
    # Nested selection intersects the parent too, but only the allowlist
    # child is plannable; the parent walk excludes the audio subtree.
    assert targeted_allowed_dirs(["examples/audio/x.opus"]) == ["examples/audio"]
    assert "examples" in intersecting_sync_dirs(["examples/audio/x.opus"])
    assert targeted_allowed_dirs(["phrases/data/"]) == []
    assert targeted_allowed_dirs(["fonts2/x.woff2"]) == []  # segment boundary


def _targeted_tmp_corpus(tmp_path: Path) -> None:
    (tmp_path / "fonts").mkdir(parents=True, exist_ok=True)
    (tmp_path / "fonts" / "f.woff2").write_bytes(b"data")
    chunk = tmp_path / "phrases" / "data" / "chunk.json"
    chunk.parent.mkdir(parents=True, exist_ok=True)
    chunk.write_text("{}", encoding="utf-8")
    example = tmp_path / "examples" / "data" / "s0001.json"
    example.parent.mkdir(parents=True, exist_ok=True)
    example.write_text("[]", encoding="utf-8")
    audio = tmp_path / "examples" / "audio" / "000001.opus"
    audio.parent.mkdir(parents=True, exist_ok=True)
    audio.write_bytes(b"opus")


def test_targeted_refusals_versioned_manifest_and_forbidden_family(tmp_path):
    _targeted_tmp_corpus(tmp_path)

    versioned = targeted_refusal_keys(tmp_path, ["dictionary/kanji.json"])
    assert [key for key, _reason in versioned] == ["dictionary/kanji.json"]
    assert "versioned" in versioned[0][1]

    manifest = targeted_refusal_keys(tmp_path, ["manifest.json"])
    assert [key for key, _reason in manifest] == ["manifest.json"]

    forbidden = targeted_refusal_keys(tmp_path, ["phrases/data/"])
    assert [key for key, _reason in forbidden] == ["phrases/data/chunk.json"]
    assert "phrases/data" in forbidden[0][1]

    # Versioned ∩ sync overlap refuses as versioned, not as a sync family.
    overlap = targeted_refusal_keys(tmp_path, ["examples/data/s0001.json"])
    assert [key for key, _reason in overlap] == ["examples/data/s0001.json"]
    assert "versioned" in overlap[0][1]


def test_targeted_refusals_none_for_allowed_and_nested_audio(tmp_path):
    _targeted_tmp_corpus(tmp_path)

    assert targeted_refusal_keys(tmp_path, ["fonts/"]) == []
    # examples/audio selection: the parent examples walk excludes the
    # audio subtree, so no examples/ local file falls into the selection.
    assert targeted_refusal_keys(tmp_path, ["examples/audio/000001.opus"]) == []


def test_filter_sync_plan_to_scope_segment_boundary():
    from _cdn_s3 import SyncPlan, SyncPlanEntry

    def entry(key):
        return SyncPlanEntry(
            key=key, local_path=Path(key), reason="new-key", local_mtime=0.0, size=1
        )

    plan = SyncPlan(
        prefix="fonts",
        entries=(
            entry("fonts/f.woff2"),
            entry("fonts/g.woff2"),
            entry("fonts2/x.woff2"),
        ),
        skipped=7,
    )

    filtered = filter_sync_plan_to_scope(plan, ["fonts/f.woff2"])

    assert [e.key for e in filtered.entries] == ["fonts/f.woff2"]
    # Family-wide skip count must not leak into the filtered plan's
    # execution progress (review Low, uwuwu #2509).
    assert filtered.skipped == 0


def test_svg_body_plausible_predicate(tmp_path):
    good = tmp_path / "good.svg"
    good.write_bytes(b'\xef\xbb\xbf  <svg xmlns="x"/>')
    prolog = tmp_path / "prolog.svg"
    prolog.write_text('<?xml version="1.0"?><svg xmlns="x"/>', encoding="utf-8")

    assert svg_body_plausible(good) is True
    assert svg_body_plausible(prolog) is False


def test_build_sync_plans_only_dirs_lists_once(tmp_path, monkeypatch):
    import deploy_cdn

    _gate_tmp_corpus(tmp_path)
    remote_map = _gate_remote_map()
    listed: list[str] = []

    def fake_list(prefix):
        listed.append(prefix)
        return remote_map.get(prefix, {})

    monkeypatch.setattr(deploy_cdn._cdn_s3, "list_remote_objects", fake_list)

    plans = build_sync_plans(tmp_path, only_dirs=["fonts"])

    assert list(plans) == ["fonts"]
    assert listed == ["fonts"]


def _targeted_rig(tmp_path, monkeypatch, remote_map):
    """_MainGateRig plus exploding Step 0 / manifest fakes: targeted mode
    must never call them (uwuwu #2509)."""
    import deploy_cdn

    rig = _MainGateRig(tmp_path, monkeypatch, local_files={}, remote_files={})

    def exploding(name):
        def _boom(*args, **kwargs):
            raise AssertionError(f"{name} must not be called in targeted mode")

        return _boom

    for name in (
        "generate_manifest",
        "regenerate_rkyv_blobs",
        "regenerate_precompute_blobs",
        "assert_rkyv_blobs_fresh",
        "generate_kanji_art_manifest",
        "upload_manifest",
    ):
        monkeypatch.setattr(deploy_cdn, name, exploding(name))

    rig.sync_manifest_updates: list[list[str]] = []
    monkeypatch.setattr(
        deploy_cdn,
        "update_sync_manifest",
        lambda _cdn_dir, keys: rig.sync_manifest_updates.append(list(keys)),
    )

    def fake_list(prefix):
        rig.list_calls.append(prefix)
        return remote_map.get(prefix, {})

    monkeypatch.setattr(deploy_cdn._cdn_s3, "list_remote_objects", fake_list)
    return rig


def _synced_keys(rig) -> list[str]:
    keys: list[str] = []
    for _args, kwargs in rig.sync_calls:
        plan = kwargs.get("plan")
        if plan is not None:
            keys.extend(entry.key for entry in plan.entries)
    return keys


def _add_extra_font(tmp_path: Path) -> None:
    font = tmp_path / "fonts" / "g.woff2"
    font.parent.mkdir(parents=True, exist_ok=True)
    font.write_bytes(b"extra!")


def test_main_targeted_dry_run_prints_selected_only_and_uploads_nothing(
    tmp_path, monkeypatch, capsys
):
    import deploy_cdn

    rig = _targeted_rig(tmp_path, monkeypatch, {"fonts": {}})
    _add_extra_font(tmp_path)
    monkeypatch.setattr(
        sys, "argv", ["deploy_cdn.py", "--dry-run", "--paths", "fonts/f.woff2"]
    )

    deploy_cdn.main()

    out = capsys.readouterr().out
    assert "fonts/f.woff2" in out
    assert "[public, max-age=31536000, immutable]" in out  # fonts tier
    assert "неотобранный дрейф пересечённых семейств: 1" in out
    assert rig.uploads == []
    assert rig.sync_calls == []  # dry-run prints itself, executes nothing
    assert rig.list_calls == ["fonts"]


def test_main_targeted_real_phase_syncs_exactly_selected(tmp_path, monkeypatch, capsys):
    import deploy_cdn

    rig = _targeted_rig(tmp_path, monkeypatch, {"fonts": {}})
    _add_extra_font(tmp_path)
    monkeypatch.setattr(sys, "argv", ["deploy_cdn.py", "--paths", "fonts/f.woff2"])

    deploy_cdn.main()

    assert _synced_keys(rig) == ["fonts/f.woff2"]
    assert rig.uploads == []  # no versioned/manifest upload_file path at all
    assert rig.sync_manifest_updates == [["fonts/f.woff2"]]
    assert "manifest.json не опубликован" in capsys.readouterr().out
    assert rig.list_calls == ["fonts"]


def test_main_targeted_force_lists_nothing_and_counts_unselected_files(
    tmp_path, monkeypatch, capsys
):
    import deploy_cdn
    from _cdn_s3 import RemoteObject

    # Same sizes remotely: without --force both fonts would be skipped.
    remote = {
        "fonts": {
            "fonts/f.woff2": RemoteObject(4, 0.0),
            "fonts/g.woff2": RemoteObject(6, 0.0),
        }
    }
    rig = _targeted_rig(tmp_path, monkeypatch, remote)
    _add_extra_font(tmp_path)
    monkeypatch.setattr(
        sys, "argv", ["deploy_cdn.py", "--paths", "fonts/f.woff2", "--force"]
    )

    deploy_cdn.main()

    assert rig.list_calls == []  # force: no listing in any phase
    assert _synced_keys(rig) == ["fonts/f.woff2"]
    out = capsys.readouterr().out
    assert "неотобранных файлов пересечённых семейств: 1" in out


@pytest.mark.parametrize("extra", [[], ["--dry-run"]])
def test_main_targeted_force_dry_run_also_lists_nothing(
    tmp_path, monkeypatch, capsys, extra
):
    import deploy_cdn

    rig = _targeted_rig(tmp_path, monkeypatch, {"fonts": {}})
    monkeypatch.setattr(
        sys, "argv", ["deploy_cdn.py", "--paths", "fonts/f.woff2", "--force", *extra]
    )

    deploy_cdn.main()

    assert rig.list_calls == []
    assert rig.uploads == []


def test_main_targeted_forbidden_family_refused_before_listing(
    tmp_path, monkeypatch, capsys
):
    import deploy_cdn

    chunk = tmp_path / "phrases" / "data" / "chunk.json"
    chunk.parent.mkdir(parents=True, exist_ok=True)
    chunk.write_text("{}", encoding="utf-8")
    rig = _targeted_rig(tmp_path, monkeypatch, {})
    monkeypatch.setattr(sys, "argv", ["deploy_cdn.py", "--paths", "phrases/data/"])

    with pytest.raises(SystemExit) as excinfo:
        deploy_cdn.main()

    assert excinfo.value.code == 1
    assert rig.list_calls == []
    assert rig.sync_calls == []
    assert rig.uploads == []
    assert "phrases/data/chunk.json" in capsys.readouterr().err


@pytest.mark.parametrize(
    "argv_path,named",
    [
        ("dictionary/kanji.json", "dictionary/kanji.json"),
        ("manifest.json", "manifest.json"),
    ],
)
def test_main_targeted_versioned_and_manifest_refused(
    tmp_path, monkeypatch, capsys, argv_path, named
):
    import deploy_cdn

    rig = _targeted_rig(tmp_path, monkeypatch, {})
    monkeypatch.setattr(sys, "argv", ["deploy_cdn.py", "--paths", argv_path])

    with pytest.raises(SystemExit) as excinfo:
        deploy_cdn.main()

    assert excinfo.value.code == 1
    assert rig.list_calls == []
    assert rig.sync_calls == []
    assert rig.uploads == []
    assert named in capsys.readouterr().err


def test_main_targeted_empty_selection_exits_1(tmp_path, monkeypatch, capsys):
    import deploy_cdn

    rig = _targeted_rig(tmp_path, monkeypatch, {"fonts": {}})
    monkeypatch.setattr(
        sys,
        "argv",
        ["deploy_cdn.py", "--dry-run", "--paths", "fonts/missing.woff2"],
    )

    with pytest.raises(SystemExit) as excinfo:
        deploy_cdn.main()

    assert excinfo.value.code == 1
    assert rig.sync_calls == []
    assert rig.uploads == []
    assert "пустой выбор" in capsys.readouterr().err


def test_main_targeted_expect_only_guards_selected_set(tmp_path, monkeypatch, capsys):
    import deploy_cdn

    rig = _targeted_rig(tmp_path, monkeypatch, {"fonts": {}})
    monkeypatch.setattr(
        sys,
        "argv",
        [
            "deploy_cdn.py",
            "--paths",
            "fonts/f.woff2",
            "--expect-only",
            "dictionary/",
        ],
    )

    with pytest.raises(SystemExit) as excinfo:
        deploy_cdn.main()

    assert excinfo.value.code == 1
    assert rig.sync_calls == []
    assert rig.uploads == []
    err = capsys.readouterr().err
    assert "(targeted)" in err
    assert "fonts/f.woff2" in err


def test_main_targeted_force_all_refused_before_dispatch(tmp_path, monkeypatch, capsys):
    import deploy_cdn

    called: list[bool] = []
    monkeypatch.setattr(
        deploy_cdn, "_force_all_deploy", lambda dry: called.append(True)
    )
    monkeypatch.setattr(
        sys, "argv", ["deploy_cdn.py", "--force-all", "--paths", "fonts/"]
    )

    with pytest.raises(SystemExit) as excinfo:
        deploy_cdn.main()

    assert excinfo.value.code == 1
    assert called == []
    assert "--paths" in capsys.readouterr().err


def test_main_targeted_verify_remote_refused_before_dispatch(monkeypatch, capsys):
    import deploy_cdn

    called: list[bool] = []
    monkeypatch.setattr(
        deploy_cdn._cdn_verify, "verify_remote", lambda url: called.append(True)
    )
    monkeypatch.setattr(
        deploy_cdn._cdn_verify, "get_cdn_base_url", lambda: "https://x.invalid"
    )
    monkeypatch.setattr(
        sys, "argv", ["deploy_cdn.py", "--verify-remote", "--paths", "fonts/"]
    )

    with pytest.raises(SystemExit) as excinfo:
        deploy_cdn.main()

    assert excinfo.value.code == 1
    assert called == []
    err = capsys.readouterr().err
    assert "--verify-remote" in err
    assert "--paths" in err


def test_main_targeted_implausible_selected_svg_refused_before_listing(
    tmp_path, monkeypatch, capsys
):
    import deploy_cdn

    frames = tmp_path / "kanji_frames"
    frames.mkdir()
    (frames / "日.svg").write_text(
        '<?xml version="1.0"?><svg xmlns="x"/>', encoding="utf-8"
    )
    rig = _targeted_rig(tmp_path, monkeypatch, {})
    monkeypatch.setattr(
        sys, "argv", ["deploy_cdn.py", "--dry-run", "--paths", "kanji_frames/"]
    )

    with pytest.raises(SystemExit) as excinfo:
        deploy_cdn.main()

    assert excinfo.value.code == 1
    assert rig.list_calls == []
    assert rig.sync_calls == []
    assert rig.uploads == []
    assert "日.svg" in capsys.readouterr().err


def test_main_targeted_plausible_selected_svg_passes(tmp_path, monkeypatch, capsys):
    import deploy_cdn

    frames = tmp_path / "kanji_frames"
    frames.mkdir()
    (frames / "日.svg").write_text('<svg xmlns="x"/>', encoding="utf-8")
    rig = _targeted_rig(tmp_path, monkeypatch, {"kanji_frames": {}})
    monkeypatch.setattr(
        sys,
        "argv",
        ["deploy_cdn.py", "--dry-run", "--paths", "kanji_frames/日.svg"],
    )

    deploy_cdn.main()

    assert "kanji_frames/日.svg" in capsys.readouterr().out
    assert rig.list_calls == ["kanji_frames"]
    assert rig.uploads == []


# --- Low-round pins (code review #2509): repeatable --paths, force x
# versioned, positive --expect-only, pitch/audio mtime semantics, empty
# selection in the real phase, Cache-Control print/execute consistency.


def test_cache_control_mismatches_none_for_allowlist_samples():
    pairs = [
        ("fonts/f.woff2", "fonts"),
        ("pitch/audio/a.opus", "pitch/audio"),
        ("kanji_frames/日.svg", "kanji_frames"),
    ]

    assert cache_control_mismatches(pairs) == []


def test_cache_control_mismatches_detects_divergence(monkeypatch):
    import deploy_cdn

    monkeypatch.setattr(
        deploy_cdn._cdn_cache,
        "cache_control_for",
        lambda key: "family" if key.endswith("/") else "key",
    )

    assert cache_control_mismatches([("fonts/f.woff2", "fonts")]) == ["fonts/f.woff2"]


def test_main_targeted_cache_control_mismatch_refused_before_sync(
    tmp_path, monkeypatch, capsys
):
    import deploy_cdn

    rig = _targeted_rig(tmp_path, monkeypatch, {"fonts": {}})
    monkeypatch.setattr(
        deploy_cdn._cdn_cache,
        "cache_control_for",
        lambda key: "family" if key.endswith("/") else "key",
    )
    monkeypatch.setattr(sys, "argv", ["deploy_cdn.py", "--paths", "fonts/f.woff2"])

    with pytest.raises(SystemExit) as excinfo:
        deploy_cdn.main()

    assert excinfo.value.code == 1
    assert rig.sync_calls == []
    assert rig.uploads == []
    assert "fonts/f.woff2" in capsys.readouterr().err


def test_main_targeted_repeatable_paths_both_selected(tmp_path, monkeypatch, capsys):
    import deploy_cdn

    rig = _targeted_rig(tmp_path, monkeypatch, {"fonts": {}})
    _add_extra_font(tmp_path)
    monkeypatch.setattr(
        sys,
        "argv",
        [
            "deploy_cdn.py",
            "--dry-run",
            "--paths",
            "fonts/f.woff2",
            "--paths",
            "fonts/g.woff2",
        ],
    )

    deploy_cdn.main()

    out = capsys.readouterr().out
    assert "fonts/f.woff2" in out
    assert "fonts/g.woff2" in out
    assert rig.list_calls == ["fonts"]  # one listing per family, not per flag
    assert rig.uploads == []
    assert rig.sync_calls == []


def test_main_targeted_force_with_versioned_key_still_refused(
    tmp_path, monkeypatch, capsys
):
    import deploy_cdn

    rig = _targeted_rig(tmp_path, monkeypatch, {})
    monkeypatch.setattr(
        sys,
        "argv",
        ["deploy_cdn.py", "--force", "--paths", "dictionary/kanji.json"],
    )

    with pytest.raises(SystemExit) as excinfo:
        deploy_cdn.main()

    assert excinfo.value.code == 1
    assert rig.list_calls == []
    assert rig.sync_calls == []
    assert rig.uploads == []
    assert "dictionary/kanji.json" in capsys.readouterr().err


def test_main_targeted_expect_only_positive_passes(tmp_path, monkeypatch):
    import deploy_cdn

    rig = _targeted_rig(tmp_path, monkeypatch, {"fonts": {}})
    monkeypatch.setattr(
        sys,
        "argv",
        [
            "deploy_cdn.py",
            "--paths",
            "fonts/f.woff2",
            "--expect-only",
            "fonts/",
        ],
    )

    deploy_cdn.main()

    assert _synced_keys(rig) == ["fonts/f.woff2"]


def test_main_targeted_empty_selection_real_phase_exits_1(
    tmp_path, monkeypatch, capsys
):
    import deploy_cdn

    rig = _targeted_rig(tmp_path, monkeypatch, {"fonts": {}})
    monkeypatch.setattr(
        sys, "argv", ["deploy_cdn.py", "--paths", "fonts/missing.woff2"]
    )

    with pytest.raises(SystemExit) as excinfo:
        deploy_cdn.main()

    assert excinfo.value.code == 1
    assert rig.sync_calls == []
    assert rig.uploads == []
    assert "пустой выбор" in capsys.readouterr().err


def _pitch_audio_corpus(tmp_path: Path) -> None:
    audio = tmp_path / "pitch" / "audio" / "a.opus"
    audio.parent.mkdir(parents=True, exist_ok=True)
    audio.write_bytes(b"opus-data")


def test_build_sync_plans_pitch_audio_is_not_size_only(tmp_path, monkeypatch):
    import deploy_cdn
    from _cdn_s3 import RemoteObject

    _pitch_audio_corpus(tmp_path)
    # Same size, ancient remote: the mtime rule schedules the file unless
    # ignore_mtime is set — pitch/audio is the one allowlist family whose
    # comparison mode is size+mtime by default.
    remote = {"pitch/audio/a.opus": RemoteObject(9, 0.0)}
    monkeypatch.setattr(
        deploy_cdn._cdn_s3, "list_remote_objects", lambda prefix: remote
    )

    plans = build_sync_plans(tmp_path, only_dirs=["pitch/audio"])
    assert plans["pitch/audio"].size_only is False
    assert [e.key for e in plans["pitch/audio"].plan.entries] == ["pitch/audio/a.opus"]

    ignored = build_sync_plans(tmp_path, ignore_mtime=True, only_dirs=["pitch/audio"])
    assert ignored["pitch/audio"].size_only is True
    assert ignored["pitch/audio"].plan.entries == ()


def test_main_targeted_pitch_audio_mtime_rule_without_ignore_mtime(
    tmp_path, monkeypatch, capsys
):
    import deploy_cdn
    from _cdn_s3 import RemoteObject

    rig = _targeted_rig(
        tmp_path,
        monkeypatch,
        {"pitch/audio": {"pitch/audio/a.opus": RemoteObject(9, 0.0)}},
    )
    _pitch_audio_corpus(tmp_path)
    monkeypatch.setattr(
        sys,
        "argv",
        ["deploy_cdn.py", "--dry-run", "--paths", "pitch/audio/a.opus"],
    )

    deploy_cdn.main()

    out = capsys.readouterr().out
    assert "pitch/audio/a.opus" in out
    assert "same-size-newer-mtime" in out
    assert rig.list_calls == ["pitch/audio"]
    assert rig.uploads == []


# --- Tester pins (#2509): explicitly selected SVGs only are gated —
# an implausible body outside the selection must not block, and the
# predicate's BOM/whitespace edges decide plausibility at the gate.


def test_svg_body_plausible_rejects_empty_and_whitespace_only(tmp_path):
    empty = tmp_path / "empty.svg"
    empty.write_bytes(b"")
    blank = tmp_path / "blank.svg"
    blank.write_bytes(b"  \n\t ")

    assert svg_body_plausible(empty) is False
    assert svg_body_plausible(blank) is False


def test_svg_body_plausible_whitespace_before_bom(tmp_path):
    body = tmp_path / "body.svg"
    body.write_bytes(b'  \xef\xbb\xbf\n<svg xmlns="x"/>')
    prolog = tmp_path / "prolog.svg"
    prolog.write_bytes(b'\xef\xbb\xbf <?xml version="1.0"?><svg xmlns="x"/>')

    assert svg_body_plausible(body) is True
    assert svg_body_plausible(prolog) is False


def test_main_targeted_unselected_implausible_svg_does_not_block_fonts(
    tmp_path, monkeypatch, capsys
):
    import deploy_cdn

    frames = tmp_path / "kanji_frames"
    frames.mkdir()
    (frames / "坏.svg").write_text(
        '<?xml version="1.0"?><svg xmlns="x"/>', encoding="utf-8"
    )
    rig = _targeted_rig(tmp_path, monkeypatch, {"fonts": {}})
    monkeypatch.setattr(
        sys,
        "argv",
        ["deploy_cdn.py", "--dry-run", "--paths", "fonts/f.woff2"],
    )

    deploy_cdn.main()

    out = capsys.readouterr().out
    assert "fonts/f.woff2" in out
    assert rig.list_calls == ["fonts"]
    assert rig.uploads == []
    assert rig.sync_calls == []


def test_main_targeted_bom_whitespace_svg_passes_gate(tmp_path, monkeypatch, capsys):
    import deploy_cdn

    frames = tmp_path / "kanji_frames"
    frames.mkdir()
    (frames / "日.svg").write_bytes(b'\xef\xbb\xbf  <svg xmlns="x"/>')
    rig = _targeted_rig(tmp_path, monkeypatch, {"kanji_frames": {}})
    monkeypatch.setattr(
        sys,
        "argv",
        ["deploy_cdn.py", "--dry-run", "--paths", "kanji_frames/日.svg"],
    )

    deploy_cdn.main()

    out = capsys.readouterr().out
    assert "kanji_frames/日.svg" in out
    assert rig.list_calls == ["kanji_frames"]
    assert rig.uploads == []


# --- Test-review delta pins (#2509, Low round): the targeted
# --ignore-mtime CLI wiring, and the kanji_animations branch of the
# targeted plausibility gate (both proven uncaught by probe mutations).


def test_main_targeted_pitch_audio_ignore_mtime_skips_same_size(
    tmp_path, monkeypatch, capsys
):
    import deploy_cdn
    from _cdn_s3 import RemoteObject

    rig = _targeted_rig(
        tmp_path,
        monkeypatch,
        {"pitch/audio": {"pitch/audio/a.opus": RemoteObject(9, 0.0)}},
    )
    _pitch_audio_corpus(tmp_path)
    monkeypatch.setattr(
        sys,
        "argv",
        [
            "deploy_cdn.py",
            "--dry-run",
            "--paths",
            "pitch/audio/a.opus",
            "--ignore-mtime",
        ],
    )

    with pytest.raises(SystemExit) as excinfo:
        deploy_cdn.main()

    # Size-only comparison under --ignore-mtime: same size means the key
    # is skipped, the selection is empty, and targeted mode refuses
    # loudly instead of printing it as selected (contrast the mtime-rule
    # pin without the flag, which selects the same key).
    assert excinfo.value.code == 1
    assert rig.list_calls == ["pitch/audio"]
    assert rig.sync_calls == []
    assert rig.uploads == []
    assert "пустой выбор" in capsys.readouterr().err


def test_main_targeted_implausible_animation_svg_refused_before_listing(
    tmp_path, monkeypatch, capsys
):
    import deploy_cdn

    animations = tmp_path / "kanji_animations"
    animations.mkdir()
    (animations / "坏.svg").write_text(
        '<?xml version="1.0"?><svg xmlns="x"/>', encoding="utf-8"
    )
    rig = _targeted_rig(tmp_path, monkeypatch, {})
    monkeypatch.setattr(
        sys,
        "argv",
        ["deploy_cdn.py", "--dry-run", "--paths", "kanji_animations/"],
    )

    with pytest.raises(SystemExit) as excinfo:
        deploy_cdn.main()

    assert excinfo.value.code == 1
    assert rig.list_calls == []
    assert rig.sync_calls == []
    assert rig.uploads == []
    assert "坏.svg" in capsys.readouterr().err


# ---------------------------------------------------------------------------
# sync-manifest.json — promotion list (uwuwu #3578 slices 1 and 4)
# ---------------------------------------------------------------------------


def _sync_corpus(tmp_path: Path) -> Path:
    (tmp_path / "phrases" / "data").mkdir(parents=True)
    (tmp_path / "phrases" / "data" / "chunk.json").write_bytes(b"mutable")
    (tmp_path / "pitch" / "audio").mkdir(parents=True)
    (tmp_path / "pitch" / "audio" / "abc.opus").write_bytes(b"voice")
    (tmp_path / "fonts").mkdir()
    (tmp_path / "fonts" / "f.woff2").write_bytes(b"font")
    (tmp_path / "examples").mkdir()
    (tmp_path / "examples" / "index.json").write_bytes(b"{}")
    (tmp_path / "examples" / "data").mkdir()
    (tmp_path / "examples" / "data" / "s0001.json").write_bytes(b"[]")
    (tmp_path / "examples" / "audio").mkdir()
    (tmp_path / "examples" / "audio" / "a.opus").write_bytes(b"clip")
    (tmp_path / "examples" / "README.md").write_text("readme")
    return tmp_path


def test_sync_manifest_entries_hash_mutable_families_only(tmp_path):
    """Mutable families carry sha256; the pitch audio fleet and size-only
    families carry size alone (promotion must never download 111k opus
    files to hash them on a tag)."""
    from deploy_cdn import sync_manifest_entries

    corpus = _sync_corpus(tmp_path)
    entries = sync_manifest_entries(corpus, {})

    assert (
        entries["phrases/data/chunk.json"]["sha256"]
        == hashlib.sha256(b"mutable").hexdigest()
    )
    assert entries["phrases/data/chunk.json"]["size"] == 7
    assert "sha256" not in entries["pitch/audio/abc.opus"]
    assert entries["pitch/audio/abc.opus"]["size"] == 5
    assert "sha256" not in entries["fonts/f.woff2"]
    assert "sha256" not in entries["examples/audio/a.opus"]
    # The child family is listed once, under its own dir — not via examples/.
    assert "examples/index.json" in entries
    assert (
        entries["examples/data/s0001.json"]["sha256"]
        == hashlib.sha256(b"[]").hexdigest()
    )
    assert "examples/README.md" not in entries


def test_sync_manifest_entries_take_versioned_overlap_hash(tmp_path):
    """A size-only key that the client manifest already hashed reuses that
    hash instead of leaving promotion size-blind."""
    from deploy_cdn import sync_manifest_entries

    corpus = _sync_corpus(tmp_path)
    entries = sync_manifest_entries(corpus, {"fonts/f.woff2": "deadbeef"})

    assert entries["fonts/f.woff2"]["sha256"] == "deadbeef"


def test_generate_sync_manifest_shape(tmp_path):
    from deploy_cdn import generate_sync_manifest

    corpus = _sync_corpus(tmp_path)
    payload = generate_sync_manifest(corpus, {})

    assert payload["version"] == 1
    assert "generated_at" in payload
    assert list(payload["files"]) == sorted(payload["files"])


def test_upload_sync_manifest_dry_run_writes_nothing(tmp_path, monkeypatch):
    from deploy_cdn import upload_sync_manifest

    corpus = _sync_corpus(tmp_path)
    calls: list[str] = []
    monkeypatch.setattr(
        "deploy_cdn._cdn_s3.upload_file", lambda *a, **k: calls.append(a[1])
    )

    upload_sync_manifest(corpus, {}, dry_run=True)

    assert calls == []
    assert not (corpus / "sync-manifest.json").exists()


def test_update_sync_manifest_merges_targeted_keys(tmp_path, monkeypatch):
    """Targeted uploads land in the bucket sync-manifest without dropping
    other families' entries (re-review Common 2)."""
    import deploy_cdn

    corpus = _sync_corpus(tmp_path)
    existing = {
        "pitch/audio/abc.opus": {"size": 5},
        "fonts/f.woff2": {"size": 999},
    }
    uploaded: dict[str, object] = {}

    def fake_download(key: str, target: Path) -> str:
        assert key == "sync-manifest.json"
        target.write_text(json.dumps({"version": 1, "files": existing}))
        return "0" * 64

    def fake_upload(local_path: Path, key: str, cache_control: str, dry_run: bool):
        uploaded["payload"] = json.loads(Path(local_path).read_text())
        uploaded["key"] = key
        uploaded["cc"] = cache_control

    monkeypatch.setattr(deploy_cdn._cdn_s3, "download_object", fake_download)
    monkeypatch.setattr(deploy_cdn._cdn_s3, "upload_file", fake_upload)

    deploy_cdn.update_sync_manifest(corpus, ["fonts/f.woff2"])

    files = uploaded["payload"]["files"]
    assert files["fonts/f.woff2"] == {"size": 4}  # refreshed from local corpus
    assert files["pitch/audio/abc.opus"] == {"size": 5}  # preserved untouched
    assert uploaded["key"] == "sync-manifest.json"
    assert uploaded["cc"] == "no-cache"
