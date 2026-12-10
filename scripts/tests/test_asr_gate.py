"""Contracts of the Ollama ASR control (uwuwu#2035).

Pure standard library: the Ollama HTTP dependency is stubbed with a local
server, and the JmdictFurigana lookups use a small in-memory fixture. The
``python-tests`` CI job has no torch, numpy or corpus mount.
"""

from __future__ import annotations

import importlib.util
import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from types import ModuleType

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]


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
    }


def test_digits_and_kanji_transcript_matches_counter_reading(
    gate: ModuleType, furigana: dict[str, set[str]]
) -> None:
    # Arrange
    transcript = "2人"
    # Act
    matched = gate.matches_reading("ふたり", transcript, furigana)
    # Assert
    assert matched is True


def test_homophone_kanji_transcript_matches_by_reading(
    gate: ModuleType, furigana: dict[str, set[str]]
) -> None:
    # Arrange
    transcript = "2時"
    # Act
    matched = gate.matches_reading("にじ", transcript, furigana)
    # Assert
    assert matched is True


def test_kana_transcript_matches_directly(
    gate: ModuleType, furigana: dict[str, set[str]]
) -> None:
    # Arrange
    transcript = "いくつ"
    # Act
    matched = gate.matches_reading("いくつ", transcript, furigana)
    # Assert
    assert matched is True


def test_decorated_transcript_is_cleaned_before_matching(
    gate: ModuleType, furigana: dict[str, set[str]]
) -> None:
    # Granite writes brackets and pipes around an otherwise correct reading.
    assert gate.strip_noise("|３本|") == "3本"
    assert gate.matches_reading("さんぼん", "|３本|", furigana) is True


def test_wrong_number_is_rejected(
    gate: ModuleType, furigana: dict[str, set[str]]
) -> None:
    # Arrange
    transcript = "8日"
    # Act
    matched = gate.matches_reading("はつか", transcript, furigana)
    # Assert
    assert matched is False


def test_empty_transcript_is_rejected(
    gate: ModuleType, furigana: dict[str, set[str]]
) -> None:
    # Arrange
    transcript = ""
    # Act
    matched = gate.matches_reading("とお", transcript, furigana)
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
