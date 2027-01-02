"""Scenario pins for the lightweight delta model.

Each `Case` is one simulated event: files in the PR diff, the push facts
or the API answers behind the push decision, the classes and components
it must produce and the flags it must reach. The push decision runs the
production `classify_push_delta` with injected facts or API answers.
"""

from __future__ import annotations

import tempfile
from dataclasses import replace
from pathlib import Path

from classify_push_delta import PushFacts, collect, decide, inputs_from_env, run
from ci_delta_model import (
    DOCS_EXTRA_FLAGS,
    HEAVY_FLAGS,
    KEEP_RUNNING,
    PR_ONLY_FLAGS,
    Case,
    classes_for,
    components_for,
    evaluate,
    matches_any,
)

REPO = "yurvon-screamo/origa"
BEFORE = "1" * 40
AFTER = "2" * 40
BASE_START = "3" * 40
BASE_NOW = "4" * 40
GATE_AT = "2026-12-08T01:45:41Z"
CREATED_AT = "2026-12-08T01:32:11Z"
RERUN_AT = "2026-12-08T01:58:57Z"


def commits_path(at: str) -> str:
    return f"/repos/yurvon-screamo/origa/commits?sha=master&until={at}&per_page=1"


PATHS = {
    "gate": f"/repos/{REPO}/commits/{BEFORE}/check-runs?per_page=100",
    "run": f"/repos/{REPO}/actions/runs/100",
    "start": commits_path(CREATED_AT),
    "rerun": commits_path(RERUN_AT),
    "completion": commits_path(GATE_AT),
    "ref": f"/repos/{REPO}/git/ref/heads/master",
    "compare": f"/repos/{REPO}/compare/{BEFORE}...{AFTER}",
}


def fake_fetch(api: dict[str, object]):
    def fetch(path: str) -> object:
        if path not in api:
            raise AssertionError(f"unexpected API call: {path}")
        return api[path]

    return fetch


def gate_stub(conclusion: str, at: str) -> dict[str, str]:
    return {
        "name": "CI Gate",
        "status": "completed",
        "conclusion": conclusion,
        "completed_at": at,
        "details_url": f"https://github.com/{REPO}/actions/runs/100/job/1",
    }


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


def run_scenarios(wf: dict, all_filters: dict[str, list[str]]) -> None:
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
        Case("root localized README", ("README.ko.md",), plain_class),
        Case("root AGENTS", ("AGENTS.md",), docs_class),
        Case("root DESIGN", ("DESIGN.md",), docs_class),
        Case("root non-markdown", ("notes.txt",), plain_class),
        Case(
            "changelog only",
            ("CHANGELOG.md",),
            docs_class,
            expect_flags={"run_changelog": True},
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
