"""Regression pin for the microsoft-prod apt-source removal (uwuwu#2670).

The GitHub runner image ships an unused ``microsoft-prod`` apt source. A
transient 403 from ``packages.microsoft.com`` made ``apt-get update`` exit
100 and turned the required CI Gate on master red (run 49713462200, job
Build Linux) — a runner lottery the project does not need, since no job
installs packages from that source. The fix removes the source list file
before every apt update that can run in a job.

Three classes of sites (16 on the pinned inventory):
- literal ``apt-get update`` in Refresh/install steps;
- indirect updates inside ``playwright install --with-deps`` steps;
- the containerised install step, where removal and update share one line.

The pin scans every workflow file, tracks the removal fact per job (reset
at each job key, which this repo writes at a four-space indent), and fails
on the first literal or indirect site without a preceding removal in the
same job. Comment lines are not sites. The site counts are pinned too:
adding or removing an apt site is a deliberate inventory change, not a
silent drift — update the counts here in the same commit.

Pure file reads, no network.
"""

from __future__ import annotations

import re
import tempfile
from pathlib import Path

_REPO_ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS_DIR = _REPO_ROOT / ".github" / "workflows"

_REMOVAL_RE = re.compile(r"\brm\s+-\S*f")

# Pinned inventory after uwuwu#2670: 13 literal + 3 indirect sites.
EXPECTED_LITERAL = 13
EXPECTED_INDIRECT = 3


def _scan(workflows_dir: Path) -> tuple[int, int, list[str]]:
    """Return (literal, indirect, uncovered) counts over the workflow files."""
    literal = 0
    indirect = 0
    uncovered: list[str] = []
    for path in sorted(workflows_dir.glob("*.yml")) + sorted(
        workflows_dir.glob("*.yaml")
    ):
        removed = False
        for lineno, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            if line.startswith("    ") and not line.startswith("     "):
                if line.rstrip().endswith(":"):
                    removed = False
            if line.lstrip().startswith("#"):
                continue
            if "microsoft-prod" in line and _REMOVAL_RE.search(line):
                removed = True
            if "apt-get update" in line:
                literal += 1
                if not removed:
                    uncovered.append(
                        f"{path.name}:{lineno}: literal apt-get update without "
                        f"prior microsoft-prod removal in job: {line.strip()}"
                    )
            if "--with-deps" in line:
                indirect += 1
                if not removed:
                    uncovered.append(
                        f"{path.name}:{lineno}: indirect apt-get update "
                        f"(--with-deps) without prior microsoft-prod removal "
                        f"in job: {line.strip()}"
                    )
    return literal, indirect, uncovered


def _write(tmp: Path, body: str) -> Path:
    workflows = tmp / ".github" / "workflows"
    workflows.mkdir(parents=True)
    (workflows / "ci.yml").write_text(body, encoding="utf-8")
    return workflows


_ONE_JOB = """\
name: CI
jobs:
    job-a:
        steps:
{steps}
"""

_REMOVAL = (
    "              run: sudo rm -fv /etc/apt/sources.list.d/microsoft-prod.list\n"
)


def test_every_apt_site_removes_microsoft_prod_first_in_its_job():
    """No apt update in any workflow runs before the removal in its job."""
    _literal, _indirect, uncovered = _scan(WORKFLOWS_DIR)

    assert uncovered == [], "uncovered apt sites:\n" + "\n".join(uncovered)


def test_apt_site_counts_match_the_pinned_inventory():
    """The site inventory is the one the uwuwu#2670 sweep covered."""
    literal, indirect, _uncovered = _scan(WORKFLOWS_DIR)

    assert (literal, indirect) == (EXPECTED_LITERAL, EXPECTED_INDIRECT), (
        f"apt site inventory drifted: literal={literal} indirect={indirect}, "
        f"pinned literal={EXPECTED_LITERAL} indirect={EXPECTED_INDIRECT} — "
        "a new apt-get update / --with-deps site needs the microsoft-prod "
        "removal before it and a deliberate count update in this pin"
    )


def test_literal_update_without_removal_is_uncovered():
    with tempfile.TemporaryDirectory() as tmp:
        workflows = _write(
            Path(tmp),
            _ONE_JOB.format(steps="            - run: sudo apt-get update\n"),
        )

        literal, indirect, uncovered = _scan(workflows)

    assert (literal, indirect) == (1, 0)
    assert len(uncovered) == 1
    assert "literal apt-get update" in uncovered[0]


def test_removal_after_update_does_not_cover_it():
    steps = "            - run: sudo apt-get update\n" + _REMOVAL
    with tempfile.TemporaryDirectory() as tmp:
        workflows = _write(Path(tmp), _ONE_JOB.format(steps=steps))

        _literal, _indirect, uncovered = _scan(workflows)

    assert len(uncovered) == 1


def test_removal_in_previous_job_does_not_cover_next_job():
    body = _ONE_JOB.format(steps=_REMOVAL) + (
        "    job-b:\n        steps:\n            - run: sudo apt-get update\n"
    )
    with tempfile.TemporaryDirectory() as tmp:
        workflows = _write(Path(tmp), body)

        _literal, _indirect, uncovered = _scan(workflows)

    assert len(uncovered) == 1
    assert uncovered[0].startswith("ci.yml:9:"), uncovered[0]


def test_same_line_removal_before_update_covers_it():
    steps = (
        "            - run: rm -fv /etc/apt/sources.list.d/microsoft-prod.list; "
        "apt-get update && apt-get install -y nsis\n"
    )
    with tempfile.TemporaryDirectory() as tmp:
        workflows = _write(Path(tmp), _ONE_JOB.format(steps=steps))

        literal, _indirect, uncovered = _scan(workflows)

    assert literal == 1
    assert uncovered == []


def test_with_deps_site_needs_removal_too():
    steps = "            - run: npx playwright install --with-deps chromium\n"
    with tempfile.TemporaryDirectory() as tmp:
        workflows = _write(Path(tmp), _ONE_JOB.format(steps=steps))

        _literal, indirect, uncovered = _scan(workflows)

    assert indirect == 1
    assert len(uncovered) == 1
    assert "--with-deps" in uncovered[0]


def test_with_deps_after_removal_is_covered():
    steps = (
        _REMOVAL + "            - run: npx playwright install --with-deps chromium\n"
    )
    with tempfile.TemporaryDirectory() as tmp:
        workflows = _write(Path(tmp), _ONE_JOB.format(steps=steps))

        _literal, indirect, uncovered = _scan(workflows)

    assert indirect == 1
    assert uncovered == []


def test_comment_mentioning_apt_get_update_is_not_a_site():
    steps = (
        "            # a comment mentioning apt-get update and --with-deps\n"
        "            - run: sudo apt-get update\n"
    )
    # The comment line is skipped, and the real update below it is covered
    # by the removal above it — no site is counted for the comment and no
    # violation is reported.
    with tempfile.TemporaryDirectory() as tmp:
        workflows = _write(
            Path(tmp),
            _ONE_JOB.format(steps=_REMOVAL + steps),
        )

        literal, indirect, uncovered = _scan(workflows)

    assert (literal, indirect) == (1, 0)
    assert uncovered == []
