"""Contracts of the counter-suffix post-processor and G1b gate.

Pure standard-library signal helpers; the ``python-tests`` job installs
only ``scripts/pyproject.toml`` (no numpy/soundfile), and the clips that these
scripts decide to ship are immutable, so the definitions are pinned here.
"""

from __future__ import annotations

import importlib.util
import math
from array import array
from pathlib import Path
from types import ModuleType

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
MODULE_PATH = REPO_ROOT / "tts" / "counter_audio_signal.py"


@pytest.fixture(scope="module")
def signal() -> ModuleType:
    spec = importlib.util.spec_from_file_location("counter_audio_signal", MODULE_PATH)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {MODULE_PATH}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def tone(
    seconds: float, amplitude: float = 0.17, lead: float = 0.0, tail: float = 0.0
) -> array[float]:
    """440 Hz tone with silent fields, 24 kHz mono."""
    rate = 24_000
    samples = [0.0] * int(round(lead * rate))
    samples += [
        amplitude * math.sin(2 * math.pi * 440 * i / rate)
        for i in range(int(round(seconds * rate)))
    ]
    samples += [0.0] * int(round(tail * rate))
    return array("f", samples)


def test_every_kana_except_small_ones_is_a_mora(signal: ModuleType) -> None:
    # Arrange
    reading = "いっぽん"
    # Act
    count = signal.moras(reading)
    # Assert
    assert count == 4


def test_v2_key_differs_from_v1_and_keeps_the_tts_marker(signal: ModuleType) -> None:
    # Arrange
    args = ("人", 1, "ひとり")
    # Act
    v1 = signal.audio_id(*args, "v1")
    v2 = signal.audio_id(*args, "v2")
    v3 = signal.audio_id(*args, "v3")
    # Assert
    assert v1 != v2 != v3
    assert len(v3) == 26 and v3.endswith("TTS")


def test_postprocess_levels_a_quiet_take_and_pads_short_fields(
    signal: ModuleType,
) -> None:
    # Arrange
    pcm = tone(0.25, amplitude=0.005, lead=0.01, tail=0.01)
    # Act
    result, reason, info = signal.postprocess(pcm)
    # Assert
    assert reason is None and result is not None
    assert abs(signal.rms_db(pcm) + info["gain"] - signal.TARGET_RMS_DB) < 0.1
    assert abs(signal.rms_db(result) - signal.TARGET_RMS_DB) < 1.5
    first, last, count = signal.loud_frames(result)
    assert first >= 5 and count - 1 - last >= 5
    assert info["gain"] > 20.0


def test_postprocess_trims_long_fields_to_their_targets(signal: ModuleType) -> None:
    # Arrange
    pcm = tone(0.25, lead=0.60, tail=0.60)
    # Act
    result, reason, _info = signal.postprocess(pcm)
    # Assert
    assert reason is None and result is not None
    first, last, count = signal.loud_frames(result)
    assert first == 10
    assert count - 1 - last == 15


def test_a_saturated_take_is_reported_instead_of_attenuated(signal: ModuleType) -> None:
    # Arrange
    pcm = tone(0.25, amplitude=0.99)
    # Act
    result, reason, _info = signal.postprocess(pcm)
    # Assert
    assert result is None and reason == "sat"


def test_gate_uses_inclusive_boundaries_and_internal_pauses(signal: ModuleType) -> None:
    # Arrange: 0.20 s of sound over 2 moras = 0.10 s/mora, fields of 0.05 s.
    pcm = tone(0.20, lead=0.05, tail=0.05)
    measured = signal.measure(pcm, "ひと")
    # Act
    result = signal.verdict(measured)
    # Assert
    assert result == []


def test_gate_rejects_a_clip_above_the_pace_boundary(signal: ModuleType) -> None:
    # Arrange: 0.12 s over 2 moras = 0.06 s/mora.
    pcm = tone(0.12, lead=0.05, tail=0.05)
    # Act
    result = signal.verdict(signal.measure(pcm, "ひと"))
    # Assert
    assert result == ["spm"]


def test_wav_roundtrip_keeps_the_gate_verdict(
    signal: ModuleType, tmp_path: Path
) -> None:
    # Arrange
    pcm = tone(0.25, lead=0.05, tail=0.05)
    path = tmp_path / "clip.wav"
    signal.write_pcm16_wav(path, pcm)
    # Act
    decoded = signal.read_pcm16_wav(path)
    # Assert
    assert signal.verdict(signal.measure(decoded, "ひと")) == []


def test_pcm16_carrier_keeps_the_gate_verdict(signal: ModuleType) -> None:
    # Arrange: the same carrier as convert_opus.sh, without an ffmpeg dependency.
    pcm = tone(0.25, lead=0.05, tail=0.05)
    # Act
    decoded = signal.dequantize_pcm16(signal.quantize_pcm16(pcm))
    # Assert
    assert signal.verdict(signal.measure(decoded, "ひと")) == []
