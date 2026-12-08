#!/usr/bin/env python3
"""Pure signal helpers shared by the counter-suffix post-processor and gate.

Only the standard library is used: the ``python-tests`` CI job installs the
``scripts`` dependency set (no numpy/soundfile) and ffmpeg is available on the
runner. The definitions below are the G1b contract from uwuwu#2035; the
expected measurements in the task body are computed with these exact rules.
"""

from __future__ import annotations

import hashlib
import json
import math
import subprocess
import wave
from array import array
from pathlib import Path

CROCKFORD = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
SMALL_KANA = frozenset("ゃゅょゎぁぃぅぇぉ")
SAMPLE_RATE = 24_000
FRAME = 240  # 10 ms at 24 kHz, no overlap; a partial last frame is dropped

TARGET_RMS_DB = -20.0
PREGAIN_PEAK_CEIL_DB = -1.0  # headroom for the opus encoder
SATURATION_PEAK = 0.95
LOUD_FRAME_DB = -40.0  # frame RMS, not frame peak
SPM_MIN, SPM_MAX = 0.10, 0.40
FIELD_MIN, FIELD_MAX = 0.02, 0.40
RMS_MIN, RMS_MAX = -28.0, -14.0
TRIM_ABOVE = 0.40
LEAD_TARGET, TAIL_TARGET = 0.10, 0.15
FIELD_PAD = 0.05


def audio_id(suffix: str, number: int, reading: str, version: str) -> str:
    """Derive the 26-char audio key; ``v2`` is the rewritten clip namespace."""
    payload = f"{suffix}|{number}|{reading}"
    if version == "v2":
        payload += "|v2"
    elif version != "v1":
        raise ValueError(f"unknown audio key version: {version}")
    random_80 = int.from_bytes(
        hashlib.sha256(payload.encode("utf-8")).digest()[:10], "big"
    )
    encoded = "".join(CROCKFORD[(random_80 >> (5 * i)) & 31] for i in range(15, -1, -1))
    return f"0000000000{encoded[:13]}TTS"


def load_readings(cdn_dir: Path, version: str) -> list[dict[str, object]]:
    """Flatten ``counters/counters.json`` into rows with the requested key."""
    data = json.loads(
        (cdn_dir / "counters" / "counters.json").read_text(encoding="utf-8")
    )
    rows: list[dict[str, object]] = []
    for entry in data["counters"]:
        suffix = str(entry["suffix"])
        for item in entry["readings"]:
            reading = str(item["reading"])
            rows.append(
                {
                    "id": audio_id(suffix, int(item["number"]), reading, version),
                    "suffix": suffix,
                    "number": int(item["number"]),
                    "reading": reading,
                }
            )
    return rows


def moras(reading: str) -> int:
    """Every kana is a mora except small kana; っ, ー and ん all count."""
    return sum(1 for ch in reading if ch not in SMALL_KANA)


def db(power: float) -> float:
    return 20.0 * math.log10(power + 1e-12)


def lin(decibels: float) -> float:
    return 10.0 ** (decibels / 20.0)


def rms_db(pcm: array[float]) -> float:
    return db(math.sqrt(math.fsum(s * s for s in pcm) / len(pcm)))


def peak(pcm: array[float]) -> float:
    return max(abs(s) for s in pcm)


def loud_frames(pcm: array[float]) -> tuple[int, int, int] | None:
    """First and last loud frame plus the frame count; frame RMS > -40 dBFS."""
    count = len(pcm) // FRAME
    threshold = lin(LOUD_FRAME_DB)
    first = last = -1
    for idx in range(count):
        start = idx * FRAME
        energy = math.fsum(s * s for s in pcm[start : start + FRAME]) / FRAME
        if math.sqrt(energy + 1e-12) > threshold:
            if first < 0:
                first = idx
            last = idx
    if first < 0:
        return None
    return first, last, count


def measure(pcm: array[float], reading: str) -> dict[str, object]:
    """Raw G1b measurements; sounding span includes internal pauses."""
    frames = loud_frames(pcm)
    if frames is None:
        return {"silent": True, "rms": rms_db(pcm), "peak": peak(pcm)}
    first, last, count = frames
    return {
        "silent": False,
        "leading_field": first * 0.01,
        "trailing_field": (count - 1 - last) * 0.01,
        "sounding": (last - first + 1) * 0.01,
        "moras": moras(reading),
        "rms": rms_db(pcm),
        "peak": peak(pcm),
    }


def verdict(measured: dict[str, object]) -> list[str]:
    """Inclusive boundaries; a saturated or silent clip never passes."""
    if bool(measured["silent"]):
        return ["silent"]
    failures: list[str] = []
    per_mora = float(measured["sounding"]) / int(measured["moras"])
    if not SPM_MIN <= per_mora <= SPM_MAX:
        failures.append("spm")
    for name, key in (
        ("leading_field", "leading_field"),
        ("trailing_field", "trailing_field"),
    ):
        if not FIELD_MIN <= float(measured[key]) <= FIELD_MAX:
            failures.append(name)
    if not RMS_MIN <= float(measured["rms"]) <= RMS_MAX:
        failures.append("rms")
    if float(measured["peak"]) > SATURATION_PEAK:
        failures.append("peak")
    return failures


def postprocess(
    pcm: array[float],
) -> tuple[array[float] | None, str | None, dict[str, float]]:
    """Level to -20 dBFS, then fix the fields; saturation goes to a retry.

    The gain is capped so the pre-codec peak stays at or below -1 dBFS. Fields
    are measured on the normalised signal; a long field is cut to 0.10 s at
    the start and 0.15 s at the end, a short field is padded to 0.05 s.
    """
    pre_peak = peak(pcm)
    if pre_peak > SATURATION_PEAK:
        return None, "sat", {"pre_peak": pre_peak}
    gain = TARGET_RMS_DB - rms_db(pcm)
    if pre_peak * lin(gain) > lin(PREGAIN_PEAK_CEIL_DB):
        gain = PREGAIN_PEAK_CEIL_DB - db(pre_peak)
    normalised = array("f", (s * lin(gain) for s in pcm))
    frames = loud_frames(normalised)
    if frames is None:
        return None, "silent", {"pre_peak": pre_peak, "gain": gain}
    first, last, count = frames
    leading = first * 0.01
    trailing = (count - 1 - last) * 0.01
    want_lead = LEAD_TARGET if leading > TRIM_ABOVE else max(leading, FIELD_PAD)
    want_tail = TAIL_TARGET if trailing > TRIM_ABOVE else max(trailing, FIELD_PAD)
    cut_left = max(0, int(round((leading - want_lead) * SAMPLE_RATE)))
    cut_right = max(0, int(round((trailing - want_tail) * SAMPLE_RATE)))
    end = len(normalised) - cut_right if cut_right else len(normalised)
    body = normalised[cut_left:end]
    pad_left = array("f", [0.0]) * max(
        0, int(round((want_lead - leading) * SAMPLE_RATE))
    )
    pad_right = array("f", [0.0]) * max(
        0, int(round((want_tail - trailing) * SAMPLE_RATE))
    )
    result = array("f", pad_left + body + pad_right)
    info = {
        "pre_peak": pre_peak,
        "gain": gain,
        "leading": leading,
        "trailing": trailing,
        "want_leading": want_lead,
        "want_trailing": want_tail,
    }
    return result, None, info


def quantize_pcm16(pcm: array[float]) -> array[int]:
    """Quantise float samples to the 16-bit carrier used by ``convert_opus.sh``."""
    return array(
        "h",
        (max(-32768, min(32767, int(round(sample * 32767.0)))) for sample in pcm),
    )


def dequantize_pcm16(samples: array[int]) -> array[float]:
    """Inverse of the carrier quantisation; used by the codec-stability test."""
    return array("f", (sample / 32767.0 for sample in samples))


def decode_opus(data: bytes) -> array[float]:
    """Decode opus to float32 mono 24 kHz with ffmpeg (the production gate path)."""
    proc = subprocess.run(
        [
            "ffmpeg",
            "-v",
            "error",
            "-f",
            "ogg",
            "-i",
            "pipe:0",
            "-f",
            "f32le",
            "-ac",
            "1",
            "-ar",
            str(SAMPLE_RATE),
            "pipe:1",
        ],
        input=data,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=True,
    )
    pcm = array("f")
    pcm.frombytes(proc.stdout)
    return pcm


def encode_opus(pcm: array[float]) -> bytes:
    """Mirror ``convert_opus.sh``: 16-bit carrier, libopus 24k mono."""
    samples = array(
        "h", (max(-32768, min(32767, int(round(s * 32767.0)))) for s in pcm)
    )
    proc = subprocess.run(
        [
            "ffmpeg",
            "-v",
            "error",
            "-f",
            "s16le",
            "-ar",
            str(SAMPLE_RATE),
            "-ac",
            "1",
            "-i",
            "pipe:0",
            "-c:a",
            "libopus",
            "-b:a",
            "24k",
            "-ac",
            "1",
            "-application",
            "audio",
            "-f",
            "ogg",
            "pipe:1",
        ],
        input=samples.tobytes(),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=True,
    )
    return proc.stdout


def read_pcm16_wav(path: Path) -> array[float]:
    """Read a 24 kHz mono 16-bit WAV without ffmpeg; other formats use ffmpeg."""
    try:
        with wave.open(str(path), "rb") as wav:
            if wav.getnchannels() == 1 and wav.getsampwidth() == 2:
                if wav.getframerate() == SAMPLE_RATE:
                    samples = array("h")
                    samples.frombytes(wav.readframes(wav.getnframes()))
                    return dequantize_pcm16(samples)
    except (wave.Error, OSError):
        pass
    proc = subprocess.run(
        [
            "ffmpeg",
            "-v",
            "error",
            "-i",
            str(path),
            "-f",
            "f32le",
            "-ac",
            "1",
            "-ar",
            str(SAMPLE_RATE),
            "pipe:1",
        ],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=True,
    )
    pcm = array("f")
    pcm.frombytes(proc.stdout)
    return pcm


def write_pcm16_wav(path: Path, pcm: array[float]) -> None:
    """Write a 24 kHz mono 16-bit WAV — the carrier ``convert_opus.sh`` encodes."""
    import wave

    samples = array(
        "h", (max(-32768, min(32767, int(round(s * 32767.0)))) for s in pcm)
    )
    with wave.open(str(path), "wb") as wav:
        wav.setnchannels(1)
        wav.setsampwidth(2)
        wav.setframerate(SAMPLE_RATE)
        wav.writeframes(samples.tobytes())
