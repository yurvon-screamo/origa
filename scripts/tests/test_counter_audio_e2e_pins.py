"""uwuwu#2035: E2E keys must use each reading's own number.

The table in ``counter_audio.steps.ts`` is a contract pin, not a derivation.
uwuwu#2035 showed that ten 本 keys were computed with number 1 for every
reading, so the browser requested a key the WASM runtime never emits. The
shared derivation lives in ``tts/counter_audio_signal.py``.
"""

from __future__ import annotations

import importlib.util
import re
import sys
from pathlib import Path
from types import ModuleType

REPO_ROOT = Path(__file__).resolve().parents[2]
SIGNAL = REPO_ROOT / "tts" / "counter_audio_signal.py"
STEPS = REPO_ROOT / "end2end" / "bdd" / "steps" / "counter_audio.steps.ts"
HON_READINGS = (
    ("いっぽん", 1),
    ("にほん", 2),
    ("さんぼん", 3),
    ("よんほん", 4),
    ("ごほん", 5),
    ("ろっぽん", 6),
    ("ななほん", 7),
    ("はっぽん", 8),
    ("きゅうほん", 9),
    ("じゅっぽん", 10),
    ("なんぼん", 0),
)


def signal_module() -> ModuleType:
    spec = importlib.util.spec_from_file_location("counter_audio_signal", SIGNAL)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {SIGNAL}")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def test_e2e_pins_use_each_reading_number() -> None:
    # Arrange
    audio_id = signal_module().audio_id
    source = STEPS.read_text(encoding="utf-8")
    pinned = dict(
        re.findall(
            r'^  ([^\s:]+): "counters/audio/([A-Z0-9]{26})\.opus",$', source, re.M
        )
    )
    # Act + Assert
    assert len(pinned) == len(HON_READINGS)
    for reading, number in HON_READINGS:
        expected = audio_id("本", number, reading, "v2")
        assert pinned.get(reading) == expected, (
            f"{reading}: expected {expected}, got {pinned.get(reading)}"
        )
