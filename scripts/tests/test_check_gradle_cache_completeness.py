"""Pins for the Gradle cache completeness probe (uwuwu#2730, slice C4).

The probe ``.github/scripts/check_gradle_cache_completeness.sh`` checks
that the restored Gradle cache carries the lint-chain coordinates whose
absence forced every Build Android onto the network (the standing
incomplete archive behind instance #2730). The seed job gates its save
on the probe (default mode: missing list + exit code); Build Android
runs it in --notice mode right after restore (always exit 0).

Version-agnostic on purpose: an AGP upgrade changes versions, not
coordinates; the accepted blind spot (a stale-version archive reading
"complete" after an AGP bump) is recorded in the task plan, not here.

Pure local runs on a fixture tree, no network.
"""

from __future__ import annotations

import subprocess
from pathlib import Path

_REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = _REPO_ROOT / ".github" / "scripts" / "check_gradle_cache_completeness.sh"

COORDINATES = [
    "com.android.tools.lint:lint-gradle",
    "org.codehaus.groovy:groovy",
    "com.google.errorprone:error_prone_annotations",
    "org.apache.httpcomponents:httpclient",
]


def _fixture_root(tmp_path: Path, present: list[str]) -> Path:
    root = tmp_path / "caches"
    for coord in present:
        group, artifact = coord.split(":")
        (root / "modules-2" / "files-2.1" / group / artifact / "1.0").mkdir(
            parents=True
        )
    return root


def _run(root: Path, *extra: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["bash", str(SCRIPT), *extra, str(root)],
        capture_output=True,
        text=True,
        check=False,
    )


def test_probe_complete_tree_exits_zero(tmp_path: Path):
    result = _run(_fixture_root(tmp_path, COORDINATES))
    assert result.returncode == 0, result.stdout + result.stderr


def test_probe_missing_coordinate_is_listed_and_nonzero(tmp_path: Path):
    missing = "org.codehaus.groovy:groovy"
    present = [c for c in COORDINATES if c != missing]
    result = _run(_fixture_root(tmp_path, present))
    assert result.returncode != 0
    assert missing in result.stdout


def test_probe_empty_tree_lists_every_coordinate(tmp_path: Path):
    result = _run(_fixture_root(tmp_path, []))
    assert result.returncode != 0
    for coord in COORDINATES:
        assert coord in result.stdout


def test_probe_notice_mode_always_exits_zero(tmp_path: Path):
    incomplete = _run(_fixture_root(tmp_path, []), "--notice")
    assert incomplete.returncode == 0
    assert "::warning::" in incomplete.stdout

    complete = _run(_fixture_root(tmp_path / "full", COORDINATES), "--notice")
    assert complete.returncode == 0
    assert "::notice::" in complete.stdout


def test_probe_artifact_dir_without_version_dir_is_missing(tmp_path: Path):
    root = _fixture_root(tmp_path, COORDINATES)
    # Drop the only version dir of one coordinate: an empty artifact
    # directory must not read as present.
    groovy = root / "modules-2" / "files-2.1" / "org.codehaus.groovy" / "groovy" / "1.0"
    groovy.rmdir()
    result = _run(root)
    assert result.returncode != 0
    assert "org.codehaus.groovy:groovy" in result.stdout
