#!/usr/bin/env python3
"""Add the opus SHA-256 to each manifest row after ``convert_opus.sh``.

The generator cannot see the encoded bytes, so this step runs once after the
single conversion and before the CDN upload. Missing opus files are a hard
abort: an immutable corpus must not ship with unverified objects.
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--manifest", required=True, type=Path)
    parser.add_argument("--opus-dir", required=True, type=Path)
    return parser.parse_args()


def main() -> None:
    args = parse_args()
    rows = json.loads(args.manifest.read_text(encoding="utf-8"))
    for row in rows:
        opus = args.opus_dir / f"{row['id']}.opus"
        if not opus.is_file():
            raise SystemExit(f"missing opus for {row['id']}: {opus}")
        row["sha256"] = hashlib.sha256(opus.read_bytes()).hexdigest()
    args.manifest.write_text(
        json.dumps(rows, ensure_ascii=False, indent=2), encoding="utf-8"
    )
    print(f"recorded sha256 for {len(rows)} opus objects", flush=True)


if __name__ == "__main__":
    main()
