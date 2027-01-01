"""Part of check_lightweight_delta.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from classify_push_delta import (  # noqa: E402
    collect,
    decide,
)
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _check_lightweight_delta_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    PUSH_CLASS_GUARD,  # noqa: F401
    HEAVY_FLAGS,  # noqa: F401
    PUSH_IF,  # noqa: F401
    check_contract,  # noqa: F401
)
from _check_lightweight_delta_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    DOCS_EXTRA_FLAGS,  # noqa: F401
    KEEP_RUNNING,  # noqa: F401
    PR_ONLY_FLAGS,  # noqa: F401
    JOB_OVERRIDES,  # noqa: F401
    ALL_COMPONENTS,  # noqa: F401
    job_for,  # noqa: F401
    COMPONENT,  # noqa: F401
    CLASS_GUARD,  # noqa: F401
    Case,  # noqa: F401
    evaluate,  # noqa: F401
    check_wiring,  # noqa: F401
)
from _check_lightweight_delta_d import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    REPO_ROOT,  # noqa: F401
    CLASS_FILTERS,  # noqa: F401
    STEP_SCRIPT,  # noqa: F401
    matches_any,  # noqa: F401
    tracked_files,  # noqa: F401
    sibling_modules,  # noqa: F401
    python_closure,  # noqa: F401
    check_step_inputs,  # noqa: F401
)
from _check_lightweight_delta_e_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    components_for,  # noqa: F401
    classes_for,  # noqa: F401
    fake_fetch,  # noqa: F401
)


REPO = "yurvon-screamo/origa"

BEFORE = "1" * 40

AFTER = "2" * 40


def check_scenario(wf: dict, all_filters: dict[str, list[str]], case: Case) -> None:
    files = case.files
    classes = classes_for(files, all_filters)
    assert classes == case.classes, f"{case.name}: class mismatch: {classes}"
    denominator = sum(matches_any(path, all_filters["changed"]) for path in files)
    assert denominator == len(files), f"{case.name}: denominator filter misses a file"
    # Execute the real guard logic; skipped steps leave the output empty,
    # which is the full-matrix default.
    if case.is_pr and case.is_sync and case.first_attempt:
        if case.api is None:
            light, _ = decide(case.push)
        else:
            inputs = {
                "repo": REPO,
                "base_ref": "master",
                "before": BEFORE,
                "after": AFTER,
                "changed_count": case.counts[0],
                "tests_count": case.counts[1],
            }
            facts, _ = collect(inputs, fake_fetch(case.api))
            light, _ = decide(facts)
    else:
        light = False
    assert light is case.expected_light, (
        f"{case.name}: push decision {light} != expected {case.expected_light}"
    )
    effective = dict(classes)
    effective["tests_only"] = classes["tests_only"] or light
    outputs = wf["jobs"]["changes"]["outputs"]
    skipped = set()
    if effective["tests_only"]:
        skipped.update(HEAVY_FLAGS)
    if effective["docs_only"]:
        skipped.update(HEAVY_FLAGS + DOCS_EXTRA_FLAGS)
    components = components_for(files, all_filters)
    if case.expect_components is not None:
        assert components == case.expect_components, (
            f"{case.name}: components {sorted(components)} != "
            f"expected {sorted(case.expect_components)}"
        )
    for flag, expected in case.expect_flags.items():
        actual = evaluate(outputs[flag], components, effective, case)
        assert actual is expected, (
            f"{case.name}: {flag} = {actual}, expected {expected}"
        )
    for flag in HEAVY_FLAGS + DOCS_EXTRA_FLAGS + KEEP_RUNNING:
        base = evaluate(
            outputs[flag], components, {"tests_only": False, "docs_only": False}, case
        )
        actual = evaluate(outputs[flag], components, effective, case)
        expected = False if flag in skipped else base
        assert actual is expected, (
            f"{case.name}: {flag} = {actual}, expected {expected}"
        )
    for flag in PR_ONLY_FLAGS:
        # No delta-class exclusions by design: the class must never
        # change a PR-only flag (see the constant's comment).
        base = evaluate(
            outputs[flag], components, {"tests_only": False, "docs_only": False}, case
        )
        actual = evaluate(outputs[flag], components, effective, case)
        assert actual is base, (
            f"{case.name}: {flag} = {actual}, expected {base} (class-independent)"
        )
