"""Pins for the self-healing Gradle seed contract (uwuwu#2730, C4).

The seed state table lives in ``seed-cache.yml``: restore-only cache
step, completeness probe, prep/build on every state except an exact
hit with a complete archive, assert before save, delete on an
incomplete exact hit, explicit save under the key captured at restore
time. The live dispatch of the branch exercised the fallback-miss and
the PR run exercised the exact-hit-complete states; the delete step
(incomplete exact hit) never ran live, so its inline bash is driven
here against a fake ``gh`` on PATH.

Pins:
- delete heals a master entry from a branch dispatch (current ref
  fails with "not found", master succeeds) and tries both refs;
- a delete that succeeds on no ref reds the tick with the explicit
  ``::error::`` message;
- the probe step's inline bash is executed against a fixture HOME and
  GITHUB_OUTPUT: a complete archive writes ``complete=true``, an
  incomplete one writes ``complete=false`` and prints the missing list
  (inverting that switch would silently skip the heal);
- the seed's gating condition keeps prep/build/assert/save tied to the
  same predicate and keeps the assert before the save;
- Build Android runs the probe in ``--notice`` mode (non-blocking
  observability) after the combined cache step that owns the writes.
"""

from __future__ import annotations

import shutil
import subprocess
from pathlib import Path

import yaml

_REPO_ROOT = Path(__file__).resolve().parents[2]
_WORKFLOWS = _REPO_ROOT / ".github" / "workflows"
_PROBE_SCRIPT = (
    _REPO_ROOT / ".github" / "scripts" / "check_gradle_cache_completeness.sh"
)
_KEY = (
    "Linux-gradle-v2-86a33dd8b619e34ddacf323b9b4401d147b7eb4784f7a9b7b8c7c851c30b3b26"
)
_GATE = "steps.gradle-cache.outputs.cache-hit != 'true' || steps.gradle-probe.outputs.complete != 'true'"
_DELETE_STEP = "Delete incomplete Gradle cache entry"
_PROBE_STEP = "Probe restored Gradle cache"
_COORDINATES = [
    ("com.android.tools.lint", "lint-gradle"),
    ("org.codehaus.groovy", "groovy"),
    ("com.google.errorprone", "error_prone_annotations"),
    ("org.apache.httpcomponents", "httpclient"),
]


def _seed_job() -> dict:
    workflow = yaml.safe_load(
        (_WORKFLOWS / "seed-cache.yml").read_text(encoding="utf-8")
    )
    return workflow["jobs"]["seed-android-gradle"]


def _step(job: dict, name: str) -> dict:
    return next(s for s in job["steps"] if s.get("name") == name)


def _run_delete_step(
    tmp_path: Path, mode: str, *, github_ref: str = "refs/heads/work/task-2730"
) -> tuple[int, str, str]:
    script = _step(_seed_job(), _DELETE_STEP)["run"]
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    log = tmp_path / "gh.log"
    fake_gh = bin_dir / "gh"
    fake_gh.write_text(
        "#!/usr/bin/env bash\n"
        'echo "$*" >> "$GH_LOG"\n'
        'case "$GH_MODE" in\n'
        "  master-only)\n"
        '    case "$*" in\n'
        '      *"--ref refs/heads/master"*) exit 0 ;;\n'
        "      *) exit 1 ;;\n"
        "    esac ;;\n"
        "  always) exit 0 ;;\n"
        "  *) exit 1 ;;\n"
        "esac\n",
        encoding="utf-8",
    )
    fake_gh.chmod(0o755)
    script_file = tmp_path / "delete.sh"
    script_file.write_text(script, encoding="utf-8")
    env = {
        "PATH": f"{bin_dir}:/usr/bin:/bin",
        "HOME": str(tmp_path),
        "GH_TOKEN": "test-token",
        "GRADLE_CACHE_KEY": _KEY,
        "GITHUB_REF": github_ref,
        "GH_LOG": str(log),
        "GH_MODE": mode,
    }
    result = subprocess.run(
        ["bash", "-e", str(script_file)],
        capture_output=True,
        text=True,
        check=False,
        env=env,
    )
    gh_log = log.read_text(encoding="utf-8") if log.exists() else ""
    return result.returncode, result.stdout + result.stderr, gh_log


def test_seed_delete_heals_master_entry_from_branch_dispatch(tmp_path: Path):
    code, out, gh_log = _run_delete_step(tmp_path, "master-only")
    assert code == 0, out
    calls = gh_log.splitlines()
    assert calls == [
        f"cache delete {_KEY} --ref refs/heads/work/task-2730",
        f"cache delete {_KEY} --ref refs/heads/master",
    ], calls


def test_seed_delete_reds_when_no_ref_has_the_entry(tmp_path: Path):
    code, out, gh_log = _run_delete_step(tmp_path, "never")
    assert code != 0
    assert (
        f"::error::could not delete incomplete Gradle cache entry {_KEY} on any ref"
        in out
    )
    assert len(gh_log.splitlines()) == 2, gh_log


def test_seed_gates_build_assert_and_save_on_the_same_predicate():
    job = _seed_job()
    names = [s.get("name") for s in job["steps"]]
    gated = [
        "Install Tauri CLI (npm)",
        "Build landing CSS",
        "Build WASM frontend",
        "Generate throwaway signing keystore for seed",
        "Build release APK (fills the Gradle cache)",
        "Assert Gradle cache complete",
        "Save Gradle cache",
    ]
    for name in gated:
        assert _step(job, name).get("if") == _GATE, f"{name}: gate drifted"

    assert names.index("Assert Gradle cache complete") < names.index(
        "Save Gradle cache"
    ), "the completeness assert must run before the save"

    delete = _step(job, _DELETE_STEP)
    assert delete["if"] == (
        "steps.gradle-cache.outputs.cache-hit == 'true' && "
        "steps.gradle-probe.outputs.complete != 'true'"
    )

    build = _step(job, "Build release APK (fills the Gradle cache)")
    build_run = build["run"]
    assert "android_build_retry.py" in build_run
    assert "--debug" not in build_run, "the seed must build the release chain"

    probe = _step(job, _PROBE_STEP)
    assert "check_gradle_cache_completeness.sh" in probe["run"]
    assert "complete=false" in probe["run"]


def _run_probe_step(
    tmp_path: Path, present: list[tuple[str, str]]
) -> tuple[int, str, str]:
    """Run the seed probe step's inline bash with a fixture HOME.

    Mirrors the runner: cwd is the workspace (the probe script path is
    relative), HOME carries ``.gradle/caches``, the step's
    ``complete=true|false`` goes to ``$GITHUB_OUTPUT``.
    """
    workspace = tmp_path / "ws"
    script_dir = workspace / ".github" / "scripts"
    script_dir.mkdir(parents=True)
    shutil.copy2(_PROBE_SCRIPT, script_dir / _PROBE_SCRIPT.name)

    home = tmp_path / "home"
    for group, artifact in present:
        (
            home
            / ".gradle"
            / "caches"
            / "modules-2"
            / "files-2.1"
            / group
            / artifact
            / "1.0"
        ).mkdir(parents=True)

    github_output = tmp_path / "github_output"
    github_output.write_text("", encoding="utf-8")

    probe = _step(_seed_job(), _PROBE_STEP)
    script_file = tmp_path / "probe-step.sh"
    script_file.write_text(probe["run"], encoding="utf-8")
    missing_file = Path("/tmp/gradle-probe-missing.txt")
    try:
        result = subprocess.run(
            ["bash", "-e", str(script_file)],
            capture_output=True,
            text=True,
            check=False,
            cwd=workspace,
            env={
                "PATH": "/usr/bin:/bin",
                "HOME": str(home),
                "GITHUB_OUTPUT": str(github_output),
            },
        )
        return (
            result.returncode,
            result.stdout + result.stderr,
            github_output.read_text(encoding="utf-8"),
        )
    finally:
        missing_file.unlink(missing_ok=True)


def test_seed_probe_step_maps_exit_code_to_complete_output(tmp_path: Path):
    """The probe step's return-code → ``complete`` switch is behaviour.

    ``complete=true`` only when the probe exits 0 (all coordinates
    present); an incomplete archive must write ``complete=false`` and
    print the missing list. The step itself always stays green so the
    seed can run the build and the delete/save sequence.
    """
    complete_code, complete_out, complete_yml = _run_probe_step(
        tmp_path / "complete", _COORDINATES
    )
    assert complete_code == 0, complete_out
    assert complete_yml.strip() == "complete=true", complete_yml
    assert "Gradle cache incomplete" not in complete_out

    incomplete_code, incomplete_out, incomplete_yml = _run_probe_step(
        tmp_path / "incomplete",
        [c for c in _COORDINATES if c != ("org.codehaus.groovy", "groovy")],
    )
    assert incomplete_code == 0, incomplete_out
    assert incomplete_yml.strip() == "complete=false", incomplete_yml
    assert "Gradle cache incomplete, missing coordinates:" in incomplete_out
    assert "org.codehaus.groovy:groovy" in incomplete_out


def test_build_android_runs_probe_as_notice_after_cache_restore():
    build_android = yaml.safe_load(
        (_WORKFLOWS / "_build-tauri.yml").read_text(encoding="utf-8")
    )["jobs"]["build-android"]
    names = [s.get("name") for s in build_android["steps"]]
    cache = _step(build_android, "Cache Gradle")
    assert cache["uses"] == "actions/cache@v6", "the release build is the key writer"
    probe = _step(build_android, "Probe Gradle cache completeness")
    command = " ".join(str(probe["run"]).split())
    assert "check_gradle_cache_completeness.sh --notice" in command
    assert names.index("Cache Gradle") < names.index(
        "Probe Gradle cache completeness"
    ), "the probe must run right after the restore"
