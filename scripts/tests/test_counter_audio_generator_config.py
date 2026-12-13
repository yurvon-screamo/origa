"""uwuwu#2035: pure configuration helpers of the rewritten generator.

The generator imports torch and IndexTTS at module level, so these tests lift
only the pure helpers from its AST — the shipped source, not a copy.
"""

from __future__ import annotations

import ast
import hashlib
import sys
from collections import namedtuple
from types import SimpleNamespace

import pytest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
GENERATOR = REPO_ROOT / "tts" / "gen_counter_audio.py"


def _helpers() -> dict[str, object]:
    tree = ast.parse(GENERATOR.read_text(encoding="utf-8"), filename=str(GENERATOR))
    keep: list[ast.stmt] = []
    names = {"number_kanji", "synth_text", "clip_seed", "voice_index"}
    for node in tree.body:
        if isinstance(node, ast.Assign) and any(
            isinstance(target, ast.Name) and target.id == "KANJI_NUMBERS"
            for target in node.targets
        ):
            keep.append(node)
        elif isinstance(node, ast.FunctionDef) and node.name in names:
            keep.append(node)
    assert len(keep) == 5, "all four helpers and KANJI_NUMBERS must be module-level"
    namespace: dict[str, object] = {"hashlib": hashlib}
    exec(
        compile(ast.Module(body=keep, type_ignores=[]), str(GENERATOR), "exec"),
        namespace,
    )
    return namespace


helpers = _helpers()


def test_kanji_number_written_form_includes_the_question_word() -> None:
    assert helpers["number_kanji"](0) == "何"
    assert helpers["number_kanji"](24) == "二十四"


def test_synth_text_uses_the_kana_reading_or_written_numeral() -> None:
    row = {"suffix": "本", "number": 1, "reading": "いっぽん"}
    assert helpers["synth_text"](row, "kana") == "いっぽん"
    assert helpers["synth_text"](row, "kanji") == "一本"


def test_seed_changes_with_the_attempt_but_not_with_the_call() -> None:
    first = helpers["clip_seed"]("key", 1)
    assert first == helpers["clip_seed"]("key", 1)
    assert first != helpers["clip_seed"]("key", 2)


def test_per_suffix_voice_is_stable_across_its_readings() -> None:
    rows = [
        {"id": "a", "suffix": "人", "number": 1, "reading": "ひとり"},
        {"id": "b", "suffix": "人", "number": 2, "reading": "ふたり"},
    ]
    assert helpers["voice_index"](rows[0], 80, "per_suffix") == helpers["voice_index"](
        rows[1], 80, "per_suffix"
    )


def test_fixed_voice_is_the_same_for_every_binding() -> None:
    rows = [
        {"id": "a", "suffix": "人", "number": 1, "reading": "ひとり"},
        {"id": "b", "suffix": "本", "number": 1, "reading": "いっぽん"},
    ]
    assert helpers["voice_index"](rows[0], 80, "fixed_1") == 1
    assert helpers["voice_index"](rows[1], 80, "fixed_1") == 1


def _manifest_helpers() -> dict[str, object]:
    """Lift the pure manifest-restore helpers; stub only WAV inspection."""
    tree = ast.parse(GENERATOR.read_text(encoding="utf-8"), filename=str(GENERATOR))
    names = {"manifest_fields", "restore_generated_fields"}
    keep = [n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name in names]
    assert len(keep) == 2
    namespace: dict[str, object] = {
        "sys": sys,
        "is_valid_clip": lambda path: True,
        "RunFlags": namedtuple("RunFlags", "pool_size config synth_mode voice_mode"),
        **helpers,
    }
    exec(
        compile(ast.Module(body=keep, type_ignores=[]), str(GENERATOR), "exec"),
        namespace,
    )
    return namespace


restore = _manifest_helpers()


def _prior_row(row: dict, attempt: int = 1, config_id: str = "a") -> dict:
    return {
        "attempt": attempt,
        "seed": helpers["clip_seed"](row["id"], attempt),
        "voice_index": helpers["voice_index"](row, 80, "fixed_1"),
        "synth_text": helpers["synth_text"](row, "kana"),
        "config_id": config_id,
        "duration": 1.25,
    }


def _inputs(prior: dict, tmp_path: Path, flags: dict | None = None) -> SimpleNamespace:
    flags = flags or {}
    return SimpleNamespace(
        out_dir=tmp_path,
        ref_pool=["ref"] * 80,
        config={"config_id": flags.get("config_id", "a")},
        synth_mode=flags.get("synth_mode", "kana"),
        voice_mode=flags.get("voice_mode", "fixed_1"),
        previous={prior["id"] if "id" in prior else "k": prior},
    )


def test_restart_does_not_reattribute_a_generated_clip(tmp_path: Path) -> None:
    row = {"id": "k", "suffix": "本", "number": 1, "reading": "いっぽん"}
    prior = _prior_row(row)
    restore["restore_generated_fields"]([row], _inputs(prior, tmp_path), 2)
    assert row["attempt"] == 1
    assert row["seed"] == prior["seed"]
    assert row["voice_index"] == prior["voice_index"]
    assert row["config_id"] == "a"
    assert row["duration"] == 1.25


def test_rejects_a_prior_clip_from_another_candidate(tmp_path: Path) -> None:
    row = {"id": "k", "suffix": "本", "number": 1, "reading": "いっぽん"}
    prior = _prior_row(row)
    prior["voice_index"] = 39
    prior["config_id"] = "a"
    inputs = _inputs(prior, tmp_path, {"config_id": "b"})
    with pytest.raises(SystemExit, match="voice_index"):
        restore["restore_generated_fields"]([row], inputs, 1)


def test_rejects_a_prior_row_without_generation_fields(tmp_path: Path) -> None:
    row = {"id": "k", "suffix": "本", "number": 1, "reading": "いっぽん"}
    with pytest.raises(SystemExit, match="duration"):
        restore["restore_generated_fields"]([row], _inputs({"attempt": 2}, tmp_path), 2)
