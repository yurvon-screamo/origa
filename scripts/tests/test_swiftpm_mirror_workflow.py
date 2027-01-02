"""Live pins for the swiftpm-mirror composite (origa#3497).

The composite in ``.github/actions/swiftpm-mirror/action.yml`` is the
production mechanism: it derives the cache key from Cargo.lock pins,
bare-clones the swift-rs mirror keeping only the pinned tag, redirects
the foreign ``swift build`` with git insteadOf rules, and fails loud on
a new remote SwiftPM dependency. Its logic is bash inside YAML, which
no cargo/pytest suite exercised before this file (the cache-budget
side is pinned in test_cleanup_cache_workflow.py).

These tests extract each step's ``run`` script verbatim from action.yml
and execute it with the GitHub runner's defaults (``bash -eo pipefail``)
against fixture HOME/Cargo.lock/git-upstream state, so a mutation of
the production bash flips them. ``cargo fetch`` is stubbed at the PATH
boundary (the detector's scan is the behaviour under test, not cargo).
The clone step's hardcoded https URL is redirected to a local bare
fixture upstream through a pre-seeded insteadOf rule, keeping the runs
offline.
"""

from __future__ import annotations

import os
import re
import shutil
import subprocess
from pathlib import Path

import pytest
import yaml

pytestmark = pytest.mark.skipif(
    shutil.which("bash") is None or shutil.which("git") is None,
    reason="swiftpm-mirror pins need bash and git",
)

_REPO_ROOT = Path(__file__).resolve().parents[2]
_ACTION_FILE = _REPO_ROOT / ".github" / "actions" / "swiftpm-mirror" / "action.yml"
_ALLOWED_URL = "https://github.com/Brendonovich/swift-rs"


def _action() -> dict:
    return yaml.safe_load(_ACTION_FILE.read_text(encoding="utf-8"))


def _step(name: str) -> dict:
    return next(s for s in _action()["runs"]["steps"] if s.get("name") == name)


def _run_step(
    tmp_path: Path, name: str, *, cwd: Path, env: dict
) -> subprocess.CompletedProcess:
    script = tmp_path / "step.sh"
    script.write_text(_step(name)["run"], encoding="utf-8")
    full_env = {**os.environ, **env}
    return subprocess.run(
        ["bash", "-eo", "pipefail", str(script)],
        cwd=cwd,
        env=full_env,
        capture_output=True,
        text=True,
        timeout=60,
    )


def _lockfile(swift_rs: str | None, tauri: str | None) -> str:
    lines = []
    for pkg, ver in (("swift-rs", swift_rs), ("tauri", tauri)):
        if ver is not None:
            lines += ["[[package]]", f'name = "{pkg}"', f'version = "{ver}"', ""]
    # A dependency mention of the same names must not read as an entry.
    lines += [
        "[[package]]",
        'name = "consumer"',
        'version = "0.1.0"',
        "dependencies = [",
        ' "swift-rs 1.0.9",',
        ' "tauri 2.12.7",',
        "]",
        "",
    ]
    return "\n".join(lines)


def _resolve_versions(tmp_path: Path, lockfile: str) -> subprocess.CompletedProcess:
    work = tmp_path / "lock"
    work.mkdir()
    (work / "Cargo.lock").write_text(lockfile, encoding="utf-8")
    output = tmp_path / "github-output"
    output.write_text("", encoding="utf-8")
    result = _run_step(
        tmp_path,
        "Resolve swift-rs and tauri versions from Cargo.lock",
        cwd=work,
        env={"GITHUB_OUTPUT": str(output)},
    )
    result.output_text = output.read_text(encoding="utf-8")
    return result


# --- Version resolution drives the cache key and the pinned tag ---------------


def test_version_resolution_reads_the_lockfile_pins(tmp_path):
    result = _resolve_versions(tmp_path, _lockfile("1.0.9", "2.12.7"))
    assert result.returncode == 0, result.stdout + result.stderr
    assert "swift_rs=1.0.9" in result.output_text
    assert "tauri=2.12.7" in result.output_text


def test_version_resolution_fails_loud_on_a_duplicate_swift_rs_entry(tmp_path):
    lockfile = (
        _lockfile("1.0.9", "2.12.7")
        + '[[package]]\nname = "swift-rs"\nversion = "9.9.9"\n'
    )
    result = _resolve_versions(tmp_path, lockfile)
    assert result.returncode == 1
    assert "::error::Cargo.lock must hold exactly one swift-rs entry" in result.stdout


def test_version_resolution_fails_loud_when_a_package_is_missing(tmp_path):
    result = _resolve_versions(tmp_path, _lockfile(None, "2.12.7"))
    assert result.returncode == 1
    assert "::error::Cargo.lock must hold exactly one swift-rs entry" in result.stdout


# --- Detector: only the mirrored remote dependency may pass -------------------


def _detector_fixture(tmp_path: Path, files: dict[str, str]) -> dict:
    home = tmp_path / "home"
    registry = home / ".cargo" / "registry" / "src" / "index.crates.io-1"
    for relpath, content in files.items():
        target = registry / relpath
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content, encoding="utf-8")
    stub_bin = tmp_path / "bin"
    stub_bin.mkdir(exist_ok=True)
    cargo = stub_bin / "cargo"
    cargo.write_text("#!/bin/bash\nexit 0\n", encoding="utf-8")
    cargo.chmod(0o755)
    return {
        "HOME": str(home),
        "FETCH_TARGET": "aarch64-apple-ios",
        "PATH": f"{stub_bin}:{os.environ['PATH']}",
    }


def _run_detector(tmp_path: Path, files: dict[str, str]) -> subprocess.CompletedProcess:
    return _run_step(
        tmp_path,
        "Assert swift-rs is the only remote SwiftPM dependency",
        cwd=tmp_path,
        env=_detector_fixture(tmp_path, files),
    )


_TAURI_API = "tauri-2.12.7/mobile/ios-api/Package.swift"
_ALLOWED_PKG = f'.package(url: "{_ALLOWED_URL}", from: "1.0.9")\n'


def test_detector_passes_when_only_the_mirrored_dependency_is_remote(tmp_path):
    result = _run_detector(tmp_path, {_TAURI_API: _ALLOWED_PKG})
    assert result.returncode == 0, result.stdout + result.stderr
    assert "scan clean" in result.stdout


def test_detector_passes_on_local_only_packages(tmp_path):
    files = {
        "tauri-plugin-aswebauth-0.1.0/ios/Package.swift": '.package(path: "../.tauri/tauri-api")\n'
    }
    result = _run_detector(tmp_path, files)
    assert result.returncode == 0, result.stdout + result.stderr


def test_detector_fails_on_an_unmirrored_remote_dependency_double_quotes(tmp_path):
    files = {
        _TAURI_API: _ALLOWED_PKG,
        "tauri-plugin-dialog-2.0.0/ios/Package.swift": '.package(url: "https://github.com/Evil/pkg", from: "1.0")\n',
    }
    result = _run_detector(tmp_path, files)
    assert result.returncode == 1
    assert (
        "unmirrored remote SwiftPM dependencies: https://github.com/Evil/pkg"
        in result.stdout
    )


def test_detector_fails_on_an_unmirrored_remote_dependency_single_quotes(tmp_path):
    files = {
        _TAURI_API: _ALLOWED_PKG,
        "tauri-plugin-dialog-2.0.0/ios/Package.swift": ".package(url: 'https://github.com/Evil/pkg', from: '1.0')\n",
    }
    result = _run_detector(tmp_path, files)
    assert result.returncode == 1
    assert "https://github.com/Evil/pkg" in result.stdout


def test_detector_ignores_remote_packages_of_unrelated_crates(tmp_path):
    files = {
        _TAURI_API: _ALLOWED_PKG,
        "someother-1.0.0/ios/Package.swift": '.package(url: "https://github.com/Evil/pkg", from: "1.0")\n',
    }
    result = _run_detector(tmp_path, files)
    assert result.returncode == 0, result.stdout + result.stderr


def test_detector_fails_loud_when_no_package_swift_is_found(tmp_path):
    result = _run_detector(tmp_path, {})
    assert result.returncode == 1
    assert "no Package.swift found" in result.stdout


# --- insteadOf redirect: both URL spellings land on the local mirror ----------


def _mirror_home(tmp_path: Path) -> Path:
    home = tmp_path / "home"
    mirror = home / "swiftpm-mirrors" / "swift-rs.git"
    mirror.mkdir(parents=True)
    subprocess.run(
        ["git", "init", "--bare", "-q", str(mirror)],
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    )
    return home


def test_apply_step_registers_both_url_spellings_idempotently(tmp_path):
    home = _mirror_home(tmp_path)
    env = {"HOME": str(home)}
    for _ in range(2):
        result = _run_step(
            tmp_path, "Apply SwiftPM mirror configuration", cwd=tmp_path, env=env
        )
        assert result.returncode == 0, result.stdout + result.stderr
    rules = subprocess.run(
        ["git", "config", "--global", "--get-regexp", r"url\..*\.insteadof"],
        env={**os.environ, **env},
        capture_output=True,
        text=True,
        timeout=30,
    ).stdout
    assert rules.count(f"{_ALLOWED_URL}\n") == 1, rules
    assert rules.count(f"{_ALLOWED_URL}.git\n") == 1, rules
    assert str(home / "swiftpm-mirrors" / "swift-rs.git") in rules


def test_insteadof_redirect_resolves_both_spellings_from_the_local_mirror_offline(
    tmp_path,
):
    # Review round (test review): the config rules alone do not prove
    # resolution — a dead proxy makes any real github.com fetch fail,
    # so a successful ls-remote of both spellings can only have come
    # from the local bare mirror.
    home = tmp_path / "home"
    mirror = home / "swiftpm-mirrors" / "swift-rs.git"
    mirror.parent.mkdir(parents=True)
    src = tmp_path / "src"
    src.mkdir()
    subprocess.run(
        ["git", "init", "-q", "-b", "main", str(src)],
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    )
    _git(src, "config", "user.email", "test@example.invalid")
    _git(src, "config", "user.name", "test")
    (src / "f.txt").write_text("marker\n", encoding="utf-8")
    _git(src, "add", ".")
    _git(src, "commit", "-qm", "init")
    _git(src, "tag", "1.0.9")
    subprocess.run(
        ["git", "clone", "--bare", "-q", str(src), str(mirror)],
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    )
    env = {"HOME": str(home)}
    result = _run_step(
        tmp_path, "Apply SwiftPM mirror configuration", cwd=tmp_path, env=env
    )
    assert result.returncode == 0, result.stdout + result.stderr
    dead_proxy = {
        **os.environ,
        **env,
        "http_proxy": "http://127.0.0.1:9",
        "https_proxy": "http://127.0.0.1:9",
        "HTTP_PROXY": "http://127.0.0.1:9",
        "HTTPS_PROXY": "http://127.0.0.1:9",
    }
    for url in (_ALLOWED_URL, f"{_ALLOWED_URL}.git"):
        listing = subprocess.run(
            ["git", "ls-remote", url],
            env=dead_proxy,
            capture_output=True,
            text=True,
            timeout=30,
        )
        assert listing.returncode == 0, f"{url}: {listing.stdout} {listing.stderr}"
        assert "refs/tags/1.0.9" in listing.stdout, f"{url}: {listing.stdout}"


def test_apply_step_fails_loud_when_the_mirror_is_missing(tmp_path):
    home = tmp_path / "home"
    home.mkdir()
    result = _run_step(
        tmp_path,
        "Apply SwiftPM mirror configuration",
        cwd=tmp_path,
        env={"HOME": str(home)},
    )
    assert result.returncode == 1
    assert "::error::swift-rs mirror missing at" in result.stdout


# --- Clone step: the mirror keeps exactly the pinned tag ----------------------


def _git(cwd: Path, *args: str) -> None:
    subprocess.run(
        ["git", "-C", str(cwd), *args],
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    )


def _upstream_home(tmp_path: Path, tags: list[str]) -> Path:
    home = tmp_path / "home"
    src = tmp_path / "upstream-src"
    src.mkdir()
    subprocess.run(
        ["git", "init", "-q", "-b", "main", str(src)],
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    )
    _git(src, "config", "user.email", "test@example.invalid")
    _git(src, "config", "user.name", "test")
    (src / "f.txt").write_text("marker\n", encoding="utf-8")
    _git(src, "add", ".")
    _git(src, "commit", "-qm", "init")
    for tag in tags:
        _git(src, "tag", tag)
    upstream = tmp_path / "upstream.git"
    subprocess.run(
        ["git", "clone", "--bare", "-q", str(src), str(upstream)],
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    )
    # Redirect the step's hardcoded https clone at the fixture upstream.
    home.mkdir(exist_ok=True)
    subprocess.run(
        ["git", "config", "--global", f"url.{upstream}.insteadOf", _ALLOWED_URL],
        check=True,
        env={**os.environ, "HOME": str(home)},
        capture_output=True,
        text=True,
        timeout=30,
    )
    return home


def _run_clone(tmp_path: Path, home: Path, version: str) -> subprocess.CompletedProcess:
    return _run_step(
        tmp_path,
        "Clone swift-rs mirror (pinned tag only)",
        cwd=tmp_path,
        env={"HOME": str(home), "SWIFT_RS_VERSION": version},
    )


def _mirror_tags(home: Path) -> list[str]:
    mirror = home / "swiftpm-mirrors" / "swift-rs.git"
    out = subprocess.run(
        ["git", "-C", str(mirror), "tag", "-l"],
        capture_output=True,
        text=True,
        timeout=30,
    ).stdout
    return out.splitlines()


def test_clone_step_prunes_every_tag_except_the_pinned_one(tmp_path):
    home = _upstream_home(tmp_path, ["0.9.0", "1.0.9", "9.9.9"])
    result = _run_clone(tmp_path, home, "1.0.9")
    assert result.returncode == 0, result.stdout + result.stderr
    assert _mirror_tags(home) == ["1.0.9"]


def test_clone_step_seeds_cleanly_when_upstream_has_only_the_pinned_tag(tmp_path):
    # origa#3497 tester pin: with no other tag to prune, the prune
    # pipeline must not kill the step (grep exits 1 on no lines and
    # pipefail propagates it) — the assert below would pass, so the
    # step itself must succeed.
    home = _upstream_home(tmp_path, ["1.0.9"])
    result = _run_clone(tmp_path, home, "1.0.9")
    assert result.returncode == 0, result.stdout + result.stderr
    assert _mirror_tags(home) == ["1.0.9"]


def test_clone_step_fails_loud_when_the_pinned_tag_is_missing_upstream(tmp_path):
    home = _upstream_home(tmp_path, ["1.0.9"])
    result = _run_clone(tmp_path, home, "8.8.8")
    assert result.returncode == 1
    assert "does not exist upstream" in result.stdout


# --- Wiring: every Apple consumer and the seed use this composite -------------


def _composite_call(job: dict) -> dict | None:
    for step in job.get("steps", []):
        if step.get("uses") == "./.github/actions/swiftpm-mirror":
            return step
    return None


def _workflow_jobs(name: str) -> dict:
    path = _REPO_ROOT / ".github" / "workflows" / name
    return yaml.safe_load(path.read_text(encoding="utf-8"))["jobs"]


@pytest.mark.parametrize(
    ("workflow", "job_name", "fetch_target"),
    [
        ("ci.yml", "macos-check", "aarch64-apple-darwin"),
        ("ci.yml", "ios-check", "aarch64-apple-ios"),
        ("_build-tauri-apple.yml", "build-ios", "aarch64-apple-ios"),
        ("_build-tauri-apple.yml", "build-macos", "aarch64-apple-darwin"),
    ],
)
def test_every_apple_job_invokes_the_mirror_with_its_own_target(
    workflow, job_name, fetch_target
):
    call = _composite_call(_workflow_jobs(workflow)[job_name])
    assert call is not None, f"{workflow}:{job_name} does not set up the mirror"
    assert call["with"]["fetch-target"] == fetch_target


_CARGO_BUILD_RE = re.compile(r"^\s*cargo\s+(check|clippy|build|tauri)\b", re.M)


def _is_cargo_build_step(step: dict) -> bool:
    return bool(_CARGO_BUILD_RE.search(str(step.get("run", ""))))


@pytest.mark.parametrize(
    ("workflow", "job_name"),
    [
        ("ci.yml", "macos-check"),
        ("ci.yml", "ios-check"),
        ("_build-tauri-apple.yml", "build-ios"),
        ("_build-tauri-apple.yml", "build-macos"),
    ],
)
def test_mirror_step_precedes_the_first_cargo_build_step(workflow, job_name):
    # Test-review Common: presence alone is not enough — a composite
    # placed after the first cargo check/clippy/build would let that
    # step's foreign `swift build` fetch github.com exactly as before
    # origa#3497, with every presence pin still green.
    steps = _workflow_jobs(workflow)[job_name]["steps"]
    composite_idx = next(
        (
            i
            for i, s in enumerate(steps)
            if s.get("uses") == "./.github/actions/swiftpm-mirror"
        ),
        None,
    )
    assert composite_idx is not None, (
        f"{workflow}:{job_name} does not set up the mirror"
    )
    cargo_idx = next((i for i, s in enumerate(steps) if _is_cargo_build_step(s)), None)
    assert cargo_idx is not None, (
        f"{workflow}:{job_name} has no cargo build step to order against"
    )
    assert composite_idx < cargo_idx, (
        f"{workflow}:{job_name}: mirror setup at step {composite_idx} must "
        f"precede the first cargo build step at {cargo_idx} "
        f"({steps[cargo_idx].get('name')!r})"
    )


def test_seed_job_invokes_the_mirror():
    call = _composite_call(_workflow_jobs("seed-cache.yml")["seed-swiftpm-mirror"])
    assert call is not None, "seed-swiftpm-mirror must seed through the composite"


def test_cache_step_has_no_restore_keys_and_keys_on_both_pins():
    cache_step = next(
        s for s in _action()["runs"]["steps"] if s.get("uses") == "actions/cache@v6"
    )
    cache_with = cache_step["with"]
    assert "restore-keys" not in cache_with, (
        "a partial restore would silently serve a superseded pin (UC-2)"
    )
    key = cache_with["key"]
    assert "steps.versions.outputs.swift_rs" in key
    assert "steps.versions.outputs.tauri" in key
    assert cache_with["path"].endswith("swiftpm-mirrors/swift-rs.git")
