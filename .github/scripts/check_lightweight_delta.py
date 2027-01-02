"""Structural check for the lightweight CI delta classes.

The class predicate lives in `changes`: all changed files must match a
test or agent-doc filter, so a mixed diff keeps the full matrix. The
check parses the workflow instead of trusting a copy of the expression,
then simulates files -> components -> counts -> run_* -> job result.
The model is in ci_delta_model, the job contracts in ci_delta_contract,
the step-input closure in ci_delta_inputs, the scenario pins in
ci_delta_scenarios; this entry orders the checks and runs them.
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path


sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_filtered_needs import check_filtered_needs  # noqa: E402
from ci_delta_contract import check_contract, check_wiring  # noqa: E402
from ci_delta_inputs import check_census, check_step_inputs  # noqa: E402
from ci_delta_model import (  # noqa: E402
    CLASS_FILTERS,
    REPO_ROOT,
    check_quantifier,
    evaluate,
    filters,
    check_quantifier_model,
    check_model,
    workflow,
)
from ci_delta_scenarios import check_runner, run_scenarios  # noqa: E402


GATE_COMPLETENESS = REPO_ROOT / ".github" / "scripts" / "check_gate_completeness.py"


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

    run_scenarios(wf, all_filters)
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
