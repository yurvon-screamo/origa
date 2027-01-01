"""Part of check_generation.py, extracted without behavior change (uwuwu#3493)."""

import json
import sys
from pathlib import Path
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _check_generation_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    LOCALES,  # noqa: F401
    ngrams_jp,  # noqa: F401
    ngrams_words,  # noqa: F401
    check_copy,  # noqa: F401
)
from _check_generation_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    MIN_FIELD_LEN,  # noqa: F401
    MIN_FIELD_LEN_KO_VI,  # noqa: F401
    check_schema,  # noqa: F401
)

STAGING = Path("/tmp/opencode/staging")


def check_examples(g: dict, keywords: list[list[str]]) -> tuple[list[str], str]:
    if not keywords:
        return [], "SKIPPED-no_kw"
    errs = []
    for ex in g.get("jp_examples", []):
        for grp in keywords:
            if not any(k in ex for k in grp):
                errs.append(f"example without form: {ex[:40]}… (missing group {grp})")
    return errs, "OK"


def run(rid: str) -> dict:
    gen_path = STAGING / "gen" / f"{rid}.json"
    ctx = json.loads((STAGING / "contexts" / f"{rid}.json").read_text(encoding="utf-8"))
    g = json.loads(gen_path.read_text(encoding="utf-8"))

    schema_errs = check_schema(g)
    kw = ctx.get("detection", {}).get("keywords", [])
    ex_errs, ex_status = check_examples(g, kw)
    copy_errs = check_copy(g, ctx)

    ok = not (schema_errs or ex_errs or copy_errs)
    return {
        "rule_id": rid,
        "ok": ok,
        "schema": schema_errs,
        "examples_audit": {"status": ex_status, "errors": ex_errs},
        "copy": copy_errs,
    }


def main() -> int:
    args = sys.argv[1:]
    rids = (
        [p.stem for p in (STAGING / "gen").glob("*.json")]
        if args == ["--all"]
        else args
    )
    all_ok = True
    for rid in rids:
        res = run(rid)
        status = "PASS" if res["ok"] else "FAIL"
        all_ok &= res["ok"]
        print(f"[{status}] {rid}")
        for k in ("schema", "copy"):
            for e in res[k]:
                print(f"    {k}: {e}")
        if res["examples_audit"]["errors"]:
            for e in res["examples_audit"]["errors"]:
                print(f"    examples: {e}")
        elif res["examples_audit"]["status"] != "OK":
            print(f"    examples: {res['examples_audit']['status']}")
    return 0 if all_ok else 1
