"""Structural check for the lightweight CI delta classes.

The class predicate lives in `changes`: all changed files must match a
test or agent-doc filter, so a mixed diff keeps the full matrix. The
check parses the workflow instead of trusting a copy of the expression,
then simulates files -> components -> counts -> run_* -> job result.
"""

from __future__ import annotations

import ast
import re
import subprocess
import sys
import tempfile
from dataclasses import dataclass, field, replace
from pathlib import Path, PurePosixPath
from typing import Sequence

import yaml

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ci_expr import eval_bool  # noqa: E402
from check_filtered_needs import IF_EXCEPTIONS, check_filtered_needs, flag_from_if  # noqa: E402
from classify_push_delta import (  # noqa: E402
    PushFacts,
    collect,
    decide,
    inputs_from_env,
    run,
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
from _check_lightweight_delta_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    matches_pattern,  # noqa: F401
    predicate_quantifier,  # noqa: F401
    imported_names,  # noqa: F401
    job_flag,  # noqa: F401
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
from _check_lightweight_delta_e import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    REPO,  # noqa: F401
    BEFORE,  # noqa: F401
    AFTER,  # noqa: F401
    components_for,  # noqa: F401
    classes_for,  # noqa: F401
    fake_fetch,  # noqa: F401
    check_scenario,  # noqa: F401
)
from _check_lightweight_delta_f import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    COMPONENT_ROOTS,  # noqa: F401
    commits_path,  # noqa: F401
    check_quantifier,  # noqa: F401
    quantifier_step,  # noqa: F401
    is_test_like,  # noqa: F401
    is_doc_like,  # noqa: F401
    check_census,  # noqa: F401
    check_model,  # noqa: F401
    gate_stub,  # noqa: F401
)


CI_FILE = REPO_ROOT / ".github" / "workflows" / "ci.yml"
GATE_COMPLETENESS = REPO_ROOT / ".github" / "scripts" / "check_gate_completeness.py"

# No PR-only flags since the Screen Examiner left CI (owner order,
# 2026-12-17, uwuwu#2647): the examiner job and its nightly workflow
# are gone; every remaining flag forces a full run off-PR.
# A repo script named anywhere in a `run:`: also behind a variable prefix
# such as `$GITHUB_WORKSPACE/`, or inside a `docker run` command line. The
# path must start a token, so `translator/scripts/x.py` is not cut into a
# `scripts/` tail. Not seen: python modules started by a shell wrapper
# (`.sh`) or through `-m`.
BASE_START = "3" * 40
BASE_NOW = "4" * 40
GATE_AT = "2026-12-08T01:45:41Z"
CREATED_AT = "2026-12-08T01:32:11Z"
RERUN_AT = "2026-12-08T01:58:57Z"


PATHS = {
    "gate": f"/repos/{REPO}/commits/{BEFORE}/check-runs?per_page=100",
    "run": f"/repos/{REPO}/actions/runs/100",
    "start": commits_path(CREATED_AT),
    "rerun": commits_path(RERUN_AT),
    "completion": commits_path(GATE_AT),
    "ref": f"/repos/{REPO}/git/ref/heads/master",
    "compare": f"/repos/{REPO}/compare/{BEFORE}...{AFTER}",
}


def workflow() -> dict:
    return yaml.safe_load(CI_FILE.read_text(encoding="utf-8"))


def filters() -> dict[str, list[str]]:
    steps = workflow()["jobs"]["changes"]["steps"]
    detectors = [s for s in steps if s.get("id") == "components"]
    assert len(detectors) == 1, "expected one component detector in changes"
    return yaml.safe_load(detectors[0]["with"]["filters"])


def check_quantifier_model() -> None:
    """Pin every refusal branch of check_quantifier on synthetic steps.

    The refused cases use plain (negation-free) filters where only one
    assert can fire, so a typo inside a condition cannot hide behind
    another branch's refusal.
    """
    plain = {"probe": ["x/**"]}
    negating = {"probe": ["x/**", "!x/docs/**"]}
    assert predicate_quantifier(quantifier_step(None)) == "some"
    assert predicate_quantifier(quantifier_step("")) == "some"
    check_quantifier(quantifier_step(None), plain)
    check_quantifier(quantifier_step("some-with-excludes"), negating)
    refused = (
        (quantifier_step("evry"), plain),
        (quantifier_step("every"), plain),
        (quantifier_step("some"), negating),
    )
    for wf, filters in refused:
        try:
            check_quantifier(wf, filters)
        except AssertionError:
            continue
        raise AssertionError(f"quantifier step must be refused: {wf}")


def api_fixture(options: dict | None = None) -> dict[str, object]:
    opts = options or {}
    created_at = opts.get("created_at", CREATED_AT)
    rerun_at = opts.get("rerun_at", CREATED_AT)
    api: dict[str, object] = {
        PATHS["gate"]: {
            "check_runs": opts.get("gates") or [gate_stub("success", GATE_AT)]
        },
        PATHS["run"]: {"created_at": created_at, "run_started_at": rerun_at},
        commits_path(created_at): [{"sha": opts.get("created_sha", BASE_START)}],
        commits_path(GATE_AT): [{"sha": opts.get("completion_sha", "5" * 40)}],
        PATHS["ref"]: {"object": {"sha": opts.get("now_sha", BASE_NOW)}},
        PATHS["compare"]: {"behind_by": opts.get("behind", 0)},
    }
    if rerun_at != created_at:
        api[commits_path(rerun_at)] = [{"sha": opts.get("rerun_sha", BASE_START)}]
    for path in opts.get("fail", ()):
        api.pop(path)
    return api


def check_runner() -> None:
    """Execute the env mapping, output and log paths, not just the decision."""
    env = {
        "GITHUB_REPOSITORY": REPO,
        "BASE_REF": "master",
        "BEFORE": BEFORE,
        "AFTER": AFTER,
        "PUSH_CHANGED_COUNT": "1",
        "PUSH_TESTS_COUNT": "2",
    }
    assert inputs_from_env(env) == {
        "repo": REPO,
        "base_ref": "master",
        "before": BEFORE,
        "after": AFTER,
        "changed_count": "1",
        "tests_count": "2",
    }
    inputs = {
        "repo": REPO,
        "base_ref": "master",
        "before": BEFORE,
        "after": AFTER,
        "changed_count": "1",
        "tests_count": "1",
    }
    with tempfile.TemporaryDirectory() as directory:
        output = str(Path(directory) / "output")
        logs: list[str] = []
        assert run(
            inputs,
            output,
            fake_fetch(api_fixture({"now_sha": BASE_START})),
            logs.append,
        )
        assert Path(output).read_text() == "tests_only=true\n"
        assert logs[-1] == "push delta: test-only delta after a green head"

        broken = api_fixture({"fail": (PATHS["compare"],), "now_sha": BASE_START})
        failed_output = str(Path(directory) / "failed")
        failed_logs: list[str] = []
        assert not run(inputs, failed_output, fake_fetch(broken), failed_logs.append)
        assert Path(failed_output).read_text() == "tests_only=false\n"
        assert any("::warning::" in line for line in failed_logs)


def main() -> None:
    wf = workflow()
    all_filters = filters()
    assert set(CLASS_FILTERS).issubset(all_filters), "class filters disappeared"
    # First, before every scenario: a misconfigured quantifier must stop
    # the guard with its own message, not with a downstream scenario diff.
    check_quantifier(wf, all_filters)
    check_quantifier_model()
    check_model()
    check_contract(wf)
    check_census(all_filters)
    check_step_inputs(wf, all_filters)
    check_filtered_needs(wf, all_filters, CLASS_FILTERS, evaluate)

    rust_test = "origa/src/domain/knowledge/lesson_builder/tests.rs"
    prod_file = "origa/src/domain/knowledge/lesson_builder/mod.rs"
    test_class = {"tests_only": True, "docs_only": False}
    docs_class = {"tests_only": False, "docs_only": True}
    plain_class = {"tests_only": False, "docs_only": False}
    scenarios = (
        Case("rust tests", (rust_test,), test_class),
        Case(
            "wasm tests", ("origa_ui/src/loaders/example_loader_tests.rs",), test_class
        ),
        Case("e2e unit tests", ("end2end/shots/capture.test.ts",), test_class),
        Case(
            "wasm nested tests module",
            ("origa_ui/src/core/selftest/tests.rs",),
            test_class,
        ),
        Case("mixed diff", (rust_test, prod_file), plain_class),
        Case("e2e docs", ("end2end/AGENTS.md", "end2end/README.md"), docs_class),
        Case("core docs", ("origa/docs/glossary.md",), docs_class),
        Case("wasm docs", ("origa_ui/AGENTS.md",), docs_class),
        Case(
            "screenshot spec",
            ("end2end/screenshots-spec/capture.spec.ts",),
            plain_class,
        ),
        Case(
            "store screenshots only",
            (
                "end2end/documentation/features/home/screenshots/home--home--desktop--ru-RU.png",
                "end2end/documentation/inventory.toml",
            ),
            plain_class,
            expect_components={"store_shots"},
            expect_flags={
                "run_cdn_download": True,
                "run_python_tests": True,
                "run_lint": False,
            },
        ),
        Case(
            "plain python file",
            ("scripts/deploy_cdn.py",),
            plain_class,
            expect_components={"python"},
            expect_flags={
                "run_e2e": False,
                "run_e2e_build": False,
            },
        ),
        Case(
            "e2e code file",
            ("end2end/shots/capture.ts",),
            plain_class,
            expect_components={"e2e"},
        ),
        Case(
            "documentation frames plus python file",
            ("end2end/documentation/inventory.toml", "scripts/deploy_cdn.py"),
            plain_class,
            expect_components={"python", "store_shots"},
        ),
        Case(
            "documentation frames plus e2e code",
            (
                "end2end/documentation/inventory.toml",
                "end2end/shots/capture.ts",
            ),
            plain_class,
            expect_components={"e2e", "store_shots"},
        ),
        Case("root README", ("README.md",), plain_class),
        Case("ci change", (".github/workflows/ci.yml",), plain_class),
        Case(
            "qlty config only",
            (".qlty/qlty.toml",),
            plain_class,
            expect_components={"ci"},
            expect_flags={"run_lint": True},
        ),
        Case("empty diff", (), plain_class),
    )

    # Push scenarios execute classify_push_delta.decide with injected facts;
    # glue scenarios below exercise collect() with injected API answers.
    green = PushFacts(
        before=BEFORE,
        after=AFTER,
        changed_count="1",
        tests_count="1",
        gate_conclusion="success",
        base_at_start=BASE_START,
        base_now=BASE_START,
        history_behind="0",
    )
    mixed = (rust_test, prod_file)
    step_wiring = ("end2end/bdd/steps/editing.ts",)
    push_scenarios = (
        Case("green head, test push", mixed, plain_class, green, True),
        Case("malformed sha", mixed, plain_class, replace(green, before="deadbeef")),
        Case("red head", mixed, plain_class, replace(green, gate_conclusion="failure")),
        Case(
            "neutral gate",
            mixed,
            plain_class,
            replace(green, gate_conclusion="neutral"),
        ),
        Case(
            "non-test push",
            step_wiring,
            classes_for(step_wiring, all_filters),
            replace(green, tests_count="0"),
        ),
        Case(
            "empty delta",
            mixed,
            plain_class,
            replace(green, changed_count="0", tests_count="0"),
        ),
        Case("base moved", mixed, plain_class, replace(green, base_now=BASE_NOW)),
        Case(
            "rewritten history", mixed, plain_class, replace(green, history_behind="2")
        ),
        Case(
            "gate unreadable",
            mixed,
            plain_class,
            replace(green, gate_error=True, gate_conclusion=""),
        ),
        Case(
            "base unreadable",
            mixed,
            plain_class,
            replace(green, base_error=True, base_at_start=""),
        ),
        Case(
            "compare unreadable",
            mixed,
            plain_class,
            replace(green, history_error=True, history_behind=""),
        ),
        Case(
            "rerun",
            mixed,
            plain_class,
            green,
            first_attempt=False,
        ),
        Case(
            "first push of PR",
            mixed,
            plain_class,
            green,
            is_sync=False,
        ),
    )
    # Glue scenarios inject API answers: current base comes from the branch
    # ref, "then" from the run's creation, not rerun start or gate completion.
    glue_scenarios = (
        Case(
            "base moved only before run",
            mixed,
            plain_class,
            api=api_fixture({"now_sha": BASE_START}),
            expected_light=True,
        ),
        Case(
            "base moved after green run",
            mixed,
            plain_class,
            api=api_fixture({"completion_sha": BASE_START, "now_sha": BASE_NOW}),
            expected_light=False,
        ),
        Case(
            "base moved during green run",
            mixed,
            plain_class,
            api=api_fixture({"completion_sha": BASE_NOW, "now_sha": BASE_NOW}),
            expected_light=False,
        ),
        Case(
            "attempt 2 gate, base moved in rerun window",
            mixed,
            plain_class,
            api=api_fixture(
                {
                    "rerun_at": RERUN_AT,
                    "created_sha": BASE_START,
                    "rerun_sha": BASE_NOW,
                    "now_sha": BASE_NOW,
                }
            ),
            expected_light=False,
        ),
        Case(
            "attempt 2 gate, base stable",
            mixed,
            plain_class,
            api=api_fixture(
                {
                    "rerun_at": RERUN_AT,
                    "rerun_sha": BASE_START,
                    "now_sha": BASE_START,
                }
            ),
            expected_light=True,
        ),
        Case(
            "two changed files, one test",
            mixed,
            plain_class,
            api=api_fixture({"now_sha": BASE_START}),
            counts=("2", "1"),
        ),
        Case(
            "gate API unreadable",
            mixed,
            plain_class,
            api=api_fixture({"fail": (PATHS["gate"],), "now_sha": BASE_START}),
        ),
        Case(
            "oldest gate instead of latest",
            mixed,
            plain_class,
            api=api_fixture(
                {
                    "gates": [
                        gate_stub("success", "2026-12-08T01:00:00Z"),
                        gate_stub("failure", GATE_AT),
                    ],
                    "now_sha": BASE_START,
                }
            ),
        ),
        Case(
            "run creation unreadable",
            mixed,
            plain_class,
            api=api_fixture({"fail": (PATHS["run"],), "now_sha": BASE_START}),
        ),
        Case(
            "base ref unreadable",
            mixed,
            plain_class,
            api=api_fixture({"fail": (PATHS["ref"],), "now_sha": BASE_START}),
        ),
        Case(
            "compare unreadable",
            mixed,
            plain_class,
            api=api_fixture({"fail": (PATHS["compare"],), "now_sha": BASE_START}),
        ),
    )
    for case in scenarios + push_scenarios + glue_scenarios:
        check_scenario(wf, all_filters, case)

    check_wiring(wf)
    check_runner()
    result = subprocess.run(
        [sys.executable, str(GATE_COMPLETENESS)],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        timeout=60,
    )
    assert result.returncode == 0, result.stdout + result.stderr
    print("Lightweight delta classes: contract and scenarios pass")


if __name__ == "__main__":
    main()
