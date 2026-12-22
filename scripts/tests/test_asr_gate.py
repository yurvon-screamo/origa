"""Contracts of the Ollama ASR control (uwuwu#2035).

Pure standard library: the Ollama HTTP dependency is stubbed with a local
server, and the JmdictFurigana lookups use a small in-memory fixture. The
``python-tests`` CI job has no torch, numpy or corpus mount.
"""

from __future__ import annotations

import importlib.util
import json
import sys
import threading
from argparse import Namespace
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from types import ModuleType

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "tts"))
import asr_text as text  # noqa: E402 - path prepared above


@pytest.fixture(scope="module")
def gate() -> ModuleType:
    spec = importlib.util.spec_from_file_location(
        "asr_gate", REPO_ROOT / "tts" / "asr_gate.py"
    )
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot load tts/asr_gate.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@pytest.fixture(scope="module")
def furigana() -> dict[str, set[str]]:
    return {
        "一人": {"ひとり", "いちにん"},
        "二人": {"ふたり", "ににん"},
        "二": {"に", "ふた"},
        "人": {"じん", "にん", "ひと"},
        "一": {"いち", "ひと"},
        "三": {"さん"},
        "本": {"ぼん", "ほん"},
        "時": {"じ", "とき"},
        "二時": {"にじ", "ふたとき"},
        "八": {"はち", "や"},
        "日": {"ひ", "か", "にち"},
        "七人": {"しちにん"},
        "七": {"しち", "なな"},
    }


def test_digits_and_kanji_transcript_matches_counter_reading(
    gate: ModuleType, furigana: dict[str, set[str]]
) -> None:
    # Arrange
    transcript = "2人"
    # Act
    matched = text.matches_reading("ふたり", transcript, furigana)
    # Assert
    assert matched is True


def test_homophone_kanji_transcript_matches_by_reading(
    gate: ModuleType, furigana: dict[str, set[str]]
) -> None:
    # Arrange
    transcript = "2時"
    # Act
    matched = text.matches_reading("にじ", transcript, furigana)
    # Assert
    assert matched is True


def test_kana_transcript_matches_directly(
    gate: ModuleType, furigana: dict[str, set[str]]
) -> None:
    # Arrange
    transcript = "いくつ"
    # Act
    matched = text.matches_reading("いくつ", transcript, furigana)
    # Assert
    assert matched is True


def test_decorated_transcript_is_cleaned_before_matching(
    gate: ModuleType, furigana: dict[str, set[str]]
) -> None:
    # Granite writes brackets and pipes around an otherwise correct reading.
    assert text.strip_noise("|３本|") == "3本"
    assert text.matches_reading("さんぼん", "|３本|", furigana) is True


def test_wrong_number_is_rejected(
    gate: ModuleType, furigana: dict[str, set[str]]
) -> None:
    # Arrange
    transcript = "8日"
    # Act
    matched = text.matches_reading("はつか", transcript, furigana)
    # Assert
    assert matched is False


def test_alternative_kana_reading_is_not_credited_either_way_round(
    furigana: dict[str, set[str]],
) -> None:
    # Arrange — the two kana readings of the counter `7人` (uwuwu#2996).
    # Act / Assert
    assert text.matches_reading("ななにん", "しちにん", furigana) is False
    assert text.matches_reading("しちにん", "ななにん", furigana) is False


def test_kanji_transcript_credits_only_the_attested_whole_word_reading(
    furigana: dict[str, set[str]],
) -> None:
    # Arrange — ASR writes `7人`; the whole-word entry attests only
    # `しちにん`, per-character recombination would invent `ななにん`.
    # Act / Assert
    assert text.matches_reading("ななにん", "七人", furigana) is False
    assert text.matches_reading("ななにん", "7人", furigana) is False
    assert text.matches_reading("しちにん", "七人", furigana) is True


def test_empty_transcript_is_rejected(
    gate: ModuleType, furigana: dict[str, set[str]]
) -> None:
    # Arrange
    transcript = ""
    # Act
    matched = text.matches_reading("とお", transcript, furigana)
    # Assert
    assert matched is False


def test_transcribe_posts_multipart_to_the_ollama_route(
    gate: ModuleType, tmp_path: Path
) -> None:
    # Arrange
    seen: dict[str, object] = {}

    class Handler(BaseHTTPRequestHandler):
        def do_POST(self) -> None:  # noqa: N802 - stdlib hook name
            length = int(self.headers["Content-Length"])
            seen["path"] = self.path
            seen["body"] = self.rfile.read(length)
            payload = json.dumps({"text": "一人"}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(payload)))
            self.end_headers()
            self.wfile.write(payload)

        def log_message(self, *_args: object) -> None:
            return

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    wav = tmp_path / "clip.wav"
    wav.write_bytes(b"RIFFfake-wav")
    try:
        # Act
        text = gate.transcribe(
            wav, f"http://127.0.0.1:{server.server_port}", "asr-test:1", "Japanese"
        )
    finally:
        server.shutdown()
        server.server_close()
        thread.join()
    # Assert
    assert text == "一人"
    assert seen["path"] == "/v1/audio/transcriptions"
    body = bytes(seen["body"])
    assert b"asr-test:1" in body and b"Japanese" in body and b"RIFFfake-wav" in body


def test_long_vowel_equals_the_plain_reading(furigana: dict[str, set[str]]) -> None:
    assert text.kana("いっつー") == "いっつう"
    assert text.matches_reading("いっつう", "いっつー", furigana) is True


def test_asr_cache_is_keyed_by_opus_bytes(
    gate: ModuleType, monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    decoded: list[Path] = []

    def fake_decode(opus: Path, target: Path) -> None:
        decoded.append(target)
        target.write_bytes(b"wav")

    monkeypatch.setattr(gate, "decode_wav", fake_decode)
    monkeypatch.setattr(gate, "transcribe", lambda wav, *args: "いつつ")
    opus_dir = tmp_path / "opus"
    work_dir = tmp_path / "cache"
    opus_dir.mkdir()
    work_dir.mkdir()
    args = Namespace(
        opus_dir=opus_dir,
        work_dir=work_dir,
        endpoint="http://unused",
        model="asr-test:1",
        language="Japanese",
    )
    row = {"id": "key", "suffix": "つ", "number": 5, "reading": "いつつ"}
    opus = opus_dir / "key.opus"
    opus.write_bytes(b"take-1")
    first = gate.check_clip(row, args, {})
    second = gate.check_clip(row, args, {})
    assert first["opus_sha256_12"] == second["opus_sha256_12"]
    assert len(decoded) == 1
    assert decoded[0].name == f"key-{first['opus_sha256_12']}.wav"
    opus.write_bytes(b"take-2")
    third = gate.check_clip(row, args, {})
    assert third["opus_sha256_12"] != first["opus_sha256_12"]
    assert len(decoded) == 2
