#!/usr/bin/env python3
"""G1b gate over the final opus clips (uwuwu#2035).

Production use measures ``--opus-dir`` as is. ``--simulate-postprocess``
applies the post-processor to a decoded take and re-encodes it once through
the same opus settings as ``convert_opus.sh`` — this is the calibration path
that reproduces the expected numbers on the 840 v1 clips.

    python3 tts/gate_counter_audio.py \
        --cdn-dir ~/origa-cdn --version v1 \
        --opus-dir ~/origa-cdn/counters/audio \
        --report gate-v1.json --simulate-postprocess --report-only
"""

from __future__ import annotations

import argparse
import json
from collections import Counter
from pathlib import Path

from counter_audio_signal import (
    decode_opus,
    encode_opus,
    load_readings,
    measure,
    postprocess,
    verdict,
)


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--cdn-dir", required=True, type=Path)
    parser.add_argument("--version", choices=("v1", "v2", "v3"), required=True)
    parser.add_argument("--opus-dir", required=True, type=Path)
    parser.add_argument("--report", required=True, type=Path)
    parser.add_argument("--simulate-postprocess", action="store_true")
    parser.add_argument(
        "--report-only", action="store_true", help="exit 0 even with failures"
    )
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
    report: list[dict[str, object]] = []
    for row in rows:
        clip_id = str(row["id"])
        source = args.opus_dir / f"{clip_id}.opus"
        entry: dict[str, object] = {
            "id": clip_id,
            "suffix": row["suffix"],
            "number": row["number"],
            "reading": row["reading"],
        }
        if not source.is_file():
            entry["failures"] = ["missing"]
            report.append(entry)
            continue
        pcm = decode_opus(source.read_bytes())
        if args.simulate_postprocess:
            processed, reason, info = postprocess(pcm)
            entry["post"] = info
            if processed is None:
                entry["failures"] = [reason if reason else "silent"]
                report.append(entry)
                continue
            pcm = decode_opus(encode_opus(processed))
        measured = measure(pcm, str(row["reading"]))
        entry["measured"] = measured
        entry["failures"] = verdict(measured)
        report.append(entry)
    failures = Counter(
        reason for entry in report for reason in [str(x) for x in entry["failures"]]
    )
    passed = sum(1 for entry in report if not entry["failures"])
    print(
        f"gate: {passed}/{len(report)} passed; failures: {dict(failures)}",
        flush=True,
    )
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(
        json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8"
    )
    if passed != len(report) and not args.report_only:
        raise SystemExit(f"{len(report) - passed} clips failed G1b — do not deploy")


if __name__ == "__main__":
    main()
