"""Part of translate_examples.py: _main_part_10, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import json
from pathlib import Path

LOCALES = ("ru", "vi", "ko")


def _main_part_10(L, done, f, files, r, rec, rows):
    by_file: dict[Path, list[dict]] = {
        f: json.loads(f.read_text(encoding="utf-8")) for f in files
    }
    for f, part in by_file.items():
        changed = False
        for r in part:
            for L in LOCALES:
                rec = done.get((r["i"], L))
                if rec and rec["gen"] and not rec["flags"]:
                    r[L] = rec["gen"]
                    changed = True
        if changed:
            f.write_text(
                json.dumps(part, ensure_ascii=False, separators=(",", ":")),
                encoding="utf-8",
            )
    filled = sum(
        1 for part in by_file.values() for r in part if all(r.get(L) for L in LOCALES)
    )
    print(
        f"merged; sentences with all 3 translations: {filled}/{len(rows)}", flush=True
    )
    return (L, r, rec)
