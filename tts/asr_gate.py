#!/usr/bin/env python3
"""Ollama ASR control for counter-suffix clips (uwuwu#2035, G1).

The mechanical G1b gate stays authoritative; this script is the independent
content check requested by the owner 08.12.2026. It transcribes each clip with
an audio-capable Ollama model, normalises the transcript through JmdictFurigana
(digits -> kanji -> kana readings) and writes a JSON report. Use the same
normaliser on native positive controls and on swapped negative controls
before trusting any verdict.

    python3 tts/asr_gate.py --cdn-dir ~/origa-cdn --version v1 \
        --opus-dir ~/origa-cdn/counters/audio \
        --furigana ~/origa-cdn/dictionaries/JmdictFurigana.txt \
        --report asr-v1.json

Only the standard library is used: ``python-tests`` installs no torch/numpy.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
import urllib.request
from pathlib import Path

from asr_text import load_furigana, matches_reading


def decode_wav(opus: Path, target: Path) -> None:
    subprocess.run(
        [
            "ffmpeg",
            "-v",
            "error",
            "-y",
            "-i",
            str(opus),
            "-ar",
            "16000",
            "-ac",
            "1",
            "-c:a",
            "pcm_s16le",
            str(target),
        ],
        check=True,
    )


def transcribe(wav: Path, endpoint: str, model: str, language: str) -> str:
    """POST the OpenAI-compatible transcription route; returns the transcript."""
    boundary = "----origa-asr-control"
    head = (
        f'--{boundary}\r\nContent-Disposition: form-data; name="model"\r\n\r\n{model}\r\n'
        f'--{boundary}\r\nContent-Disposition: form-data; name="language"\r\n\r\n{language}\r\n'
        f'--{boundary}\r\nContent-Disposition: form-data; name="file"; filename="clip.wav"\r\n'
        "Content-Type: audio/wav\r\n\r\n"
    )
    body = head.encode() + wav.read_bytes() + f"\r\n--{boundary}--\r\n".encode()
    request = urllib.request.Request(
        f"{endpoint}/v1/audio/transcriptions",
        data=body,
        headers={"Content-Type": f"multipart/form-data; boundary={boundary}"},
    )
    with urllib.request.urlopen(request, timeout=300) as response:
        return str(json.loads(response.read())["text"])


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--cdn-dir", required=True, type=Path)
    parser.add_argument("--version", choices=("v1", "v2", "v3"), default="v3")
    parser.add_argument("--opus-dir", required=True, type=Path)
    parser.add_argument("--furigana", required=True, type=Path)
    parser.add_argument("--report", required=True, type=Path)
    parser.add_argument("--model", default="ibm/granite5-speech:2b")
    parser.add_argument("--endpoint", default="http://127.0.0.1:11434")
    parser.add_argument("--language", default="Japanese")
    parser.add_argument(
        "--work-dir", type=Path, default=Path("/tmp/opencode/asr-control")
    )
    parser.add_argument(
        "--sample", type=Path, help="JSON list of [suffix, number] pairs"
    )
    parser.add_argument(
        "--native-map",
        type=Path,
        help="JSON map of native .opus stem -> expected reading",
    )
    parser.add_argument(
        "--swap",
        action="store_true",
        help="negative control: pair audio with another reading",
    )
    parser.add_argument("--limit", type=int, default=0)
    return parser.parse_args()


def select_rows(args: argparse.Namespace, load_readings) -> list[dict]:
    """Apply the optional native map, binding sample, limit and negative swap."""
    if args.native_map:
        native = json.loads(args.native_map.read_text(encoding="utf-8"))
        rows = [
            {"id": key, "suffix": "", "number": 0, "reading": reading}
            for key, reading in native.items()
        ]
    else:
        rows = load_readings(args.cdn_dir.expanduser(), args.version)
    if args.sample:
        wanted = {
            (str(s), int(n))
            for s, n in json.loads(args.sample.read_text(encoding="utf-8"))
        }
        rows = [r for r in rows if (r["suffix"], r["number"]) in wanted]
    if args.limit > 0:
        rows = rows[: args.limit]
    if args.swap:
        if not rows:
            sys.exit("--swap needs a non-empty row set")
        readings = [str(r["reading"]) for r in rows[1:]] + [str(rows[0]["reading"])]
        rows = [dict(row, reading=reading) for row, reading in zip(rows, readings)]
    return rows


def check_clip(
    row: dict, args: argparse.Namespace, furigana: dict[str, set[str]]
) -> dict:
    """One clip: decode/cache by opus bytes, transcribe and compare the reading."""
    clip_id = str(row["id"])
    source = args.opus_dir / f"{clip_id}.opus"
    base = {
        "id": clip_id,
        "suffix": row["suffix"],
        "number": row["number"],
        "expected": row["reading"],
        "asr": None,
        "match": False,
        "opus_sha256_12": None,
    }
    if not source.is_file():
        return base
    # The key has no config/attempt namespace: include the opus bytes so a
    # retry or a different candidate cannot reuse a stale transcript.
    digest = hashlib.sha256(source.read_bytes()).hexdigest()[:12]
    wav = args.work_dir / f"{clip_id}-{digest}.wav"
    if not wav.is_file():
        decode_wav(source, wav)
    transcript = transcribe(wav, args.endpoint, args.model, args.language)
    return dict(
        base,
        asr=transcript,
        opus_sha256_12=digest,
        match=matches_reading(str(row["reading"]), transcript, furigana),
    )


def main() -> None:
    args = parse_args()
    from counter_audio_signal import load_readings

    rows = select_rows(args, load_readings)
    furigana = load_furigana(args.furigana.expanduser())
    args.work_dir.mkdir(parents=True, exist_ok=True)
    report: list[dict[str, object]] = []
    for row in rows:
        item = check_clip(row, args, furigana)
        report.append(item)
        print(
            f"{item['id']} {item['expected']} <- {item['asr']!r} {item['match']}",
            flush=True,
        )
    hits = sum(1 for row in report if row["match"])
    print(f"ASR {args.model}: {hits}/{len(report)} matched", flush=True)
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(
        json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8"
    )


if __name__ == "__main__":
    main()
