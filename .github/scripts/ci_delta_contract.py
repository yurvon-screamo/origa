"""Contract between the `changes` job and the jobs it gates.

Reads `ci.yml` and refuses a workflow that drifted from the lightweight
delta design: the `changes` job must derive the classes the way the
classifier script does, the push classifier must own its API glue, the
push guard must sit only on heavy flags, and every gated job must read
exactly its own flag in both its `if` and the gate assertion.
"""

from __future__ import annotations

import re

import yaml

from ci_delta_model import (
    ALL_COMPONENTS,
    DOCS_EXTRA_FLAGS,
    HEAVY_FLAGS,
    KEEP_RUNNING,
    PR_ONLY_FLAGS,
    PUSH_CLASS_GUARD,
    Case,
    evaluate,
    job_for,
)

PUSH_IF = " ".join(
    (
        "github.event_name == 'pull_request' &&",
        "github.event.action == 'synchronize' &&",
        "github.run_attempt == 1",
    )
)


def check_contract(wf: dict) -> None:
    outputs = wf["jobs"]["changes"]["outputs"]
    assert "tests_only" in outputs and "docs_only" in outputs
    permissions = wf["jobs"]["changes"]["permissions"]
    assert permissions.get("checks") == "read", (
        "push classifier cannot read CI Gate without checks: read"
    )
    assert permissions.get("actions") == "read", (
        "push classifier cannot read the green run creation without actions: read"
    )
    steps = wf["jobs"]["changes"]["steps"]
    classifiers = [s for s in steps if s.get("id") == "delta_class"]
    assert len(classifiers) == 1, "the delta_class step must be the class source"
    script = str(classifiers[0].get("run") or "")
    for token in (
        '"$CHANGED_COUNT" != "0"',
        '"$CHANGED_COUNT" = "$TESTS_COUNT"',
        '"$CHANGED_COUNT" = "$DOCS_MD_COUNT"',
        '>> "$GITHUB_OUTPUT"',
    ):
        assert token in script, f"classifier lost its predicate: {token}"

    assert "push_tests_only" not in outputs, "unused job output must not be exported"
    push_steps = [s for s in steps if s.get("id") == "push_files"]
    assert len(push_steps) == 1, "the push_files step must be the delta source"
    push = push_steps[0]
    push_with = push.get("with", {})
    assert push_with.get("token") == "", "push delta must use git diff, not the PR API"
    assert push_with.get("base") == "${{ github.event.before }}", (
        "push delta must start at the previous head"
    )
    assert "ref" not in push_with, (
        "ref is ignored on PR events; checkout the head instead"
    )
    components_step = next(s for s in steps if s.get("id") == "components")
    full_filters = yaml.safe_load(components_step["with"]["filters"])
    push_filters = yaml.safe_load(str(push_with.get("filters") or ""))
    assert set(push_filters) == {"changed", "tests"}, (
        "push delta only needs the denominator and the test filter"
    )
    for name in ("changed", "tests"):
        assert push_filters[name] == full_filters[name], (
            f"push delta {name} filter drifted from components"
        )
    for step_id in ("push_head", "push_files", "push_class"):
        matched = [s for s in steps if s.get("id") == step_id]
        assert len(matched) == 1, f"expected one {step_id} step"
        step_if = " ".join(str(matched[0].get("if") or "").split())
        assert step_if == PUSH_IF, f"{step_id}: unexpected step guard: {step_if}"
    head_with = next(s for s in steps if s.get("id") == "push_head")["with"]
    assert head_with.get("ref") == "${{ github.event.after }}", (
        "checkout must land on the pushed head; PR GITHUB_SHA is the merge commit"
    )
    classifier = next(s for s in steps if s.get("id") == "push_class")
    assert classifier.get("run") == "python3 .github/scripts/classify_push_delta.py", (
        "all API collection must live in the classifier, not in shell glue"
    )
    classifier_env = classifier.get("env", {})
    assert classifier_env.get("BASE_REF") == "${{ github.event.pull_request.base.ref }}"
    assert classifier_env.get("GH_TOKEN") == "${{ github.token }}"
    expected_env = {
        "PUSH_CHANGED_COUNT": "${{ steps.push_files.outputs.changed_count }}",
        "PUSH_TESTS_COUNT": "${{ steps.push_files.outputs.tests_count }}",
        "BEFORE": "${{ github.event.before }}",
        "AFTER": "${{ github.event.after }}",
    }
    for key, value in expected_env.items():
        assert classifier_env.get(key) == value, f"{key}: wrong source in workflow"
    assert "BASE_SHA" not in classifier_env, (
        "event base.sha is stale on synchronize; use the branch ref instead"
    )
    assert classifier.get("continue-on-error") is not True, (
        "push_class failures must be red, never a silent full matrix"
    )

    for flag, expr in outputs.items():
        if flag.startswith("run_"):
            has_guard = PUSH_CLASS_GUARD in str(expr)
            assert has_guard == (flag in HEAVY_FLAGS), (
                f"{flag}: push guard must be present only on heavy flags"
            )
    gate = "\n".join(str(s.get("run") or "") for s in wf["jobs"]["check"]["steps"])
    assert '== "skipped" && "$run" == "false"' in gate, (
        "the gate must accept skipped only with run=false"
    )
    assert "always()" in str(wf["jobs"]["check"].get("if")), "gate lost if: always()"


def check_wiring(wf: dict) -> None:
    gate = "\n".join(str(s.get("run") or "") for s in wf["jobs"]["check"]["steps"])
    for flag in HEAVY_FLAGS + DOCS_EXTRA_FLAGS + KEEP_RUNNING + PR_ONLY_FLAGS:
        job = job_for(flag)
        assert job in wf["jobs"], f"no job for {flag}"
        if_wf = str(wf["jobs"][job].get("if"))
        assert if_wf.count(flag) == 1, f"{job} must read only its own flag"
        assert re.search(r'gate "' + job + r'".*?outputs\.' + flag, gate), (
            f"{job}: gate assertion must use {flag}"
        )
    outputs = wf["jobs"]["changes"]["outputs"]
    non_pr = Case("non-PR", (), is_pr=False)
    for flag in outputs:
        if flag.startswith("run_"):
            result = evaluate(
                outputs[flag],
                ALL_COMPONENTS,
                {"tests_only": False, "docs_only": False},
                non_pr,
            )
            if flag in PR_ONLY_FLAGS:
                assert result is False, (
                    f"{flag}: PR-only by design, non-PR must stay off"
                )
            else:
                assert result, f"{flag}: non-PR events must force a full run"
