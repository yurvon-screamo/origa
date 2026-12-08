"""uwuwu#2035: E2E keys must use each reading's own number.

The table in ``counter_audio.steps.ts`` is a contract pin, not a derivation.
uwuwu#2035 showed that ten 本 keys were computed with number 1 for every
reading, so the browser requested a key the WASM runtime never emits.
"""

from __future__ import annotations

import ast
import re
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
GENERATOR = REPO_ROOT / "tts" / "gen_counter_audio.py"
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


def generator_audio_id():
    tree = ast.parse(GENERATOR.read_text(encoding="utf-8"), filename=str(GENERATOR))
    keep = []
    for node in tree.body:
        if isinstance(node, ast.Assign) and any(
            isinstance(target, ast.Name) and target.id == "CROCKFORD"
            for target in node.targets
        ):
            keep.append(node)
        elif isinstance(node, ast.FunctionDef) and node.name == "audio_id":
            keep.append(node)
    namespace: dict[str, object] = {"hashlib": __import__("hashlib")}
    exec(
        compile(ast.Module(body=keep, type_ignores=[]), str(GENERATOR), "exec"),
        namespace,
    )
    return namespace["audio_id"]


def test_e2e_pins_use_each_reading_number() -> None:
    # Arrange
    audio_id = generator_audio_id()
    source = STEPS.read_text(encoding="utf-8")
    pinned = dict(
        re.findall(
            r'^  ([^\s:]+): "counters/audio/([A-Z0-9]{26})\.opus",$', source, re.M
        )
    )
    # Act + Assert
    assert len(pinned) == len(HON_READINGS)
    for reading, number in HON_READINGS:
        expected = audio_id("本", number, reading)
        assert pinned.get(reading) == expected, (
            f"{reading}: expected {expected}, got {pinned.get(reading)}"
        )
