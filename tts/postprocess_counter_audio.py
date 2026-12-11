#!/usr/bin/env python3
"""Post-process counter-suffix WAVs before the single opus conversion.

Usage (from the tts work dir):

    python3 tts/postprocess_counter_audio.py \
        --cdn-dir ~/origa-cdn --version v3 \
        --src-dir out/counters --out-dir out/counters_processed

Level first (-20 dBFS, pre-codec peak capped at -1 dBFS), then fields on the
normalised signal. A saturated take is reported for a retry; it is never
attenuated. The shared ``tts/convert_opus.sh`` is not modified.
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

from counter_audio_signal import (
    load_readings,
    postprocess,
    read_pcm16_wav,
    write_pcm16_wav,
)


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--cdn-dir", required=True, type=Path)
    parser.add_argument("--version", choices=("v1", "v2", "v3"), required=True)
    parser.add_argument("--src-dir", required=True, type=Path)
    parser.add_argument("--out-dir", required=True, type=Path)
    parser.add_argument("--report", type=Path)
    parser.add_argument("--limit", type=int, default=0, help="0 = full corpus")
    parser.add_argument(
        "--sample", type=Path, help="JSON list of [suffix, number] pairs"
    )
    return parser.parse_args()


def main() -> None:
    args = parse_args()
    rows = load_readings(args.cdn_dir.expanduser(), args.version)
    if args.sample:
        wanted = {
            (str(pair[0]), int(pair[1]))
            for pair in json.loads(args.sample.read_text(encoding="utf-8"))
        }
        rows = [row for row in rows if (row["suffix"], row["number"]) in wanted]
    if args.limit > 0:
        rows = rows[: args.limit]
    args.out_dir.mkdir(parents=True, exist_ok=True)
    report: list[dict[str, object]] = []
    for row in rows:
        clip_id = str(row["id"])
        source = args.src_dir / f"{clip_id}.wav"
        entry: dict[str, object] = {
            "id": clip_id,
            "suffix": row["suffix"],
            "number": row["number"],
            "reading": row["reading"],
        }
        if not source.is_file():
            entry["status"] = "missing"
            report.append(entry)
            continue
        pcm = read_pcm16_wav(source)
        result, reason, info = postprocess(pcm)
        entry.update(info)
        if result is None:
            entry["status"] = reason if reason else "silent"
        else:
            write_pcm16_wav(args.out_dir / f"{clip_id}.wav", result)
            entry["status"] = "ok"
        report.append(entry)
    counts: dict[str, int] = {}
    for entry in report:
        status = str(entry["status"])
        counts[status] = counts.get(status, 0) + 1
    print(f"postprocessed: {len(report)} rows, {counts}", flush=True)
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(
            json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8"
        )
    broken = sum(counts.get(status, 0) for status in ("missing", "silent", "sat"))
    if broken:
        raise SystemExit(
            f"{broken} rows are missing, silent or saturated — do not convert"
        )


if __name__ == "__main__":
    main()
