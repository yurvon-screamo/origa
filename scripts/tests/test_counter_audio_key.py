"""uwuwu#1038/#2035: pin the counter-audio key contract on the Python side.

Every recorded clip is addressed by a content-derived ULID key. The Rust
runtime (``origa::dictionary::counters::counter_audio_path``) and the offline
generator must derive the *same* key: a drift in either implementation makes
the runtime 404 every immutable clip and silently degrade to platform TTS.

Since uwuwu#2035 the derivation lives once in ``tts/counter_audio_signal.py``
(a standard-library module) and the generator imports it. The generator itself
imports the whole IndexTTS stack at module level, so CI cannot import it; the
test checks the import edge from the shipped source and pins the vectors on
the reusable module.
"""

from __future__ import annotations

import importlib.util
import json
import sys
from pathlib import Path
from types import ModuleType

_REPO_ROOT = Path(__file__).resolve().parents[2]
_GENERATOR = _REPO_ROOT / "tts" / "gen_counter_audio.py"
_SIGNAL = _REPO_ROOT / "tts" / "counter_audio_signal.py"


def _signal_module() -> ModuleType:
    spec = importlib.util.spec_from_file_location("counter_audio_signal", _SIGNAL)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {_SIGNAL}")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


signal = _signal_module()
audio_id = signal.audio_id
load_readings = signal.load_readings


def test_generator_reuses_the_shared_derivation() -> None:
    source = _GENERATOR.read_text(encoding="utf-8")
    assert "from counter_audio_signal import load_readings" in source
    assert "def audio_id(" not in source, "a second Python key derivation drifted"


def test_generator_key_matches_runtime_contract_vectors():
    # Same vectors as origa/src/dictionary/counters.rs::
    # counter_audio_path_matches_the_generator_contract and the wasm pin
    # counter_binding_path_matches_the_generator_key.
    assert audio_id("本", 1, "いっぽん", "v2") == "0000000000A1A7DK2DEYD7YTTS"
    assert audio_id("つ", 1, "ひとつ", "v2") == "0000000000CH1MVSS6SMHETTTS"
    assert audio_id("つ", 2, "ふたつ", "v2") == "0000000000AA87VE35N1RVXTTS"
    assert audio_id("つ", 3, "みっつ", "v2") == "0000000000P9H49YC5SKMQTTTS"


def test_v2_key_differs_from_v1():
    # uwuwu#2035: the rewritten clip mints a new immutable object; v1 is kept.
    assert audio_id("本", 1, "いっぽん", "v2") != audio_id("本", 1, "いっぽん", "v1")


def test_every_content_field_changes_the_key():
    # A reading edit mints a new immutable object instead of overwriting the
    # old one; number and suffix are equally part of the identity.
    base = audio_id("本", 1, "いっぽん", "v2")
    assert audio_id("本", 2, "いっぽん", "v2") != base, "number is part of the key"
    assert audio_id("本", 1, "いちほん", "v2") != base, "reading is part of the key"
    assert audio_id("枚", 1, "いっぽん", "v2") != base, "suffix is part of the key"


def test_key_shape_is_immutable_ulid_with_trailing_tts_marker():
    key = audio_id("つ", 5, "いつつ", "v2")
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
    assert load_readings(tmp_path, "v2") == [
        {
            "id": "0000000000A1A7DK2DEYD7YTTS",
            "suffix": "本",
            "number": 1,
            "reading": "いっぽん",
        },
        {
            "id": audio_id("本", 2, "にほん", "v2"),
            "suffix": "本",
            "number": 2,
            "reading": "にほん",
        },
    ]
