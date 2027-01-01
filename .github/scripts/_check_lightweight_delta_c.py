"""Part of check_lightweight_delta.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import re
from dataclasses import dataclass, field
from ci_expr import eval_bool  # noqa: E402
from classify_push_delta import (  # noqa: E402
    PushFacts,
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

DOCS_EXTRA_FLAGS = (
    "run_cdn_download",
    "run_test",
    "run_wasm_test",
    "run_python_tests",
)

KEEP_RUNNING = ("run_lint", "run_e2e_matrix_guard")

PR_ONLY_FLAGS: tuple[str, ...] = ()

JOB_OVERRIDES = {
    "run_macos_check": "macos-check",
    "run_ios_check": "ios-check",
    "run_e2e": "e2e",
    "run_docker_landing": "docker-build-landing",
    "run_docker_ui": "docker-build-ui",
}

ALL_COMPONENTS = set("core wasm e2e tauri landing utils tts python ci".split())


def job_for(flag: str) -> str:
    return JOB_OVERRIDES.get(flag, flag.removeprefix("run_").replace("_", "-"))


COMPONENT = re.compile(r"steps\.components\.outputs\.([a-z0-9_]+) == 'true'")

CLASS_GUARD = re.compile(
    r"steps\.(?:delta_class|push_class)\.outputs\.([a-z_]+) != 'true'"
)


@dataclass(frozen=True)
class Case:
    """One simulated event: files in the PR diff, expected classes and guards."""

    name: str
    files: tuple[str, ...]
    classes: dict[str, bool] = field(default_factory=dict)
    push: PushFacts = field(default_factory=PushFacts)
    api: dict[str, object] | None = None
    expected_light: bool = False
    counts: tuple[str, str] = ("1", "1")
    is_sync: bool = True
    first_attempt: bool = True
    is_pr: bool = True
    expect_components: set[str] | None = None
    expect_flags: dict[str, bool] = field(default_factory=dict)


def evaluate(
    expr: str, components: set[str], classes: dict[str, bool], case: Case
) -> bool:
    text = str(expr).strip()
    if text.startswith("${{") and text.endswith("}}"):
        text = text[3:-2].strip()
    text = re.sub(
        r"github\.event_name == 'pull_request'",
        "True" if case.is_pr else "False",
        text,
    )
    text = re.sub(
        r"github\.event_name != 'pull_request'",
        "False" if case.is_pr else "True",
        text,
    )
    text = COMPONENT.sub(lambda m: str(m.group(1) in components), text)
    text = CLASS_GUARD.sub(lambda m: str(not classes.get(m.group(1), False)), text)
    text = re.sub(r"github\.actor != 'dependabot\[bot\]'", "True", text)
    unknown = re.sub(r"[\s()&|]|True|False", "", text)
    assert not unknown, f"unparsed expression tokens: {unknown}"
    return eval_bool(text.replace("&&", " and ").replace("||", " or "))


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
