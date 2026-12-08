"""uwuwu#1038: pin the counter-audio key contract on the generator side.

Every recorded clip is addressed by a content-derived ULID key. The Rust
runtime (``origa::dictionary::counters::counter_audio_path``) and the
generator (``tts/gen_counter_audio.py::audio_id``) must derive the *same*
key: a drift in either implementation makes the runtime 404 every
immutable clip and silently degrade to platform TTS — the exact failure
the shared-contract vectors exist to prevent. The Rust vectors are pinned
in ``counters.rs`` and in the wasm suite; this module pins the Python side
against the same vectors.

``gen_counter_audio.py`` imports the whole IndexTTS stack at module level
(torch, soundfile, indextts), none of which is a dependency of the pytest
job. The test therefore lifts only the ``CROCKFORD`` constant and the
``audio_id`` function out of the shipped source AST and executes them in a
minimal namespace. It exercises the real source — not a reimplementation —
without dragging the model dependencies into CI.
"""

from __future__ import annotations

import ast
import hashlib
import json
from pathlib import Path

_REPO_ROOT = Path(__file__).resolve().parents[2]
_GENERATOR = _REPO_ROOT / "tts" / "gen_counter_audio.py"


def _generator_functions():
    """Lift the pure helpers from the shipped generator source, not a copy."""
    tree = ast.parse(_GENERATOR.read_text(encoding="utf-8"), filename=str(_GENERATOR))
    namespace = {"hashlib": hashlib, "json": json, "Path": Path}
    kept = []
    for node in tree.body:
        if isinstance(node, ast.Assign) and any(
            isinstance(target, ast.Name) and target.id == "CROCKFORD"
            for target in node.targets
        ):
            kept.append(node)
        elif isinstance(node, ast.FunctionDef) and node.name in {
            "audio_id",
            "load_readings",
        }:
            kept.append(node)
    assert len(kept) == 3, (
        "the generator must define CROCKFORD, audio_id and load_readings at module level"
    )
    exec(  # noqa: S102 - test rig, restricted to the three extracted nodes
        compile(ast.Module(body=kept, type_ignores=[]), str(_GENERATOR), "exec"),
        namespace,
    )
    return namespace["audio_id"], namespace["load_readings"]


audio_id, load_readings = _generator_functions()


def test_generator_key_matches_runtime_contract_vectors():
    # Same vectors as origa/src/dictionary/counters.rs::
    # counter_audio_path_matches_the_generator_contract and the wasm pin
    # counter_binding_path_matches_the_generator_key.
    assert audio_id("本", 1, "いっぽん") == "0000000000A1A7DK2DEYD7YTTS"
    assert audio_id("つ", 1, "ひとつ") == "0000000000CH1MVSS6SMHETTTS"
    assert audio_id("つ", 2, "ふたつ") == "0000000000AA87VE35N1RVXTTS"
    assert audio_id("つ", 3, "みっつ") == "0000000000P9H49YC5SKMQTTTS"


def test_v2_key_differs_from_v1():
    # uwuwu#2035: the rewritten clip mints a new immutable object; v1 is kept.
    assert audio_id("本", 1, "いっぽん") != audio_id("本", 1, "いっぽん", "v1")


def test_every_content_field_changes_the_key():
    # A reading edit mints a new immutable object instead of overwriting the
    # old one; number and suffix are equally part of the identity.
    base = audio_id("本", 1, "いっぽん")
    assert audio_id("本", 2, "いっぽん") != base, "number is part of the key"
    assert audio_id("本", 1, "いちほん") != base, "reading is part of the key"
    assert audio_id("枚", 1, "いっぽん") != base, "suffix is part of the key"


def test_key_shape_is_immutable_ulid_with_trailing_tts_marker():
    key = audio_id("つ", 5, "いつつ")
    assert len(key) == 26
    assert key[:10] == "0000000000", "zero timestamp part (naming convention)"
    assert key.endswith("TTS"), "TTS marker at the tail, as in the runtime key"
    assert all(char in "0123456789ABCDEFGHJKMNPQRSTVWXYZ" for char in key[:-3]), (
        "Crockford base32 payload"
    )


def test_load_readings_uses_the_pinned_key_for_every_binding(tmp_path):
    # The one production call site of audio_id: a changed row mapping here
    # would silently desynchronise the corpus from the runtime contract.
    corpus = tmp_path / "counters"
    corpus.mkdir()
    (corpus / "counters.json").write_text(
        json.dumps(
            {
                "counters": [
                    {
                        "suffix": "本",
                        "readings": [
                            {"number": 1, "reading": "いっぽん"},
                            {"number": 2, "reading": "にほん"},
                        ],
                    }
                ]
            }
        ),
        encoding="utf-8",
    )
    assert load_readings(tmp_path) == [
        {
            "id": "0000000000A1A7DK2DEYD7YTTS",
            "suffix": "本",
            "number": 1,
            "reading": "いっぽん",
        },
        {
            "id": audio_id("本", 2, "にほん"),
            "suffix": "本",
            "number": 2,
            "reading": "にほん",
        },
    ]
