"""Guards for the store screenshot folder (task #1778).

The folder is a local carrier of baseline frames. A frame without a manifest
row is not proof, and a frame copied from a legacy CDN asset is not a fresh
capture. The PR gate is a pure decision table over changed paths; it is
tested here without running git.
"""

from __future__ import annotations

import hashlib
import struct
import subprocess
import zlib
from pathlib import Path

import pytest

import _store_screenshots_contract as contract
import store_screenshots as ss


@pytest.fixture(autouse=True)
def _git_facts(monkeypatch: pytest.MonkeyPatch) -> None:
    """A tmp fixture is not a git tree: pin the two tree-dependent facts."""
    monkeypatch.setattr(ss, "head_commit", lambda root: "a" * 40)


def _png(width: int, height: int) -> bytes:
    """A minimal PNG with a real IHDR — enough for the size contract."""
    signature = b"\x89PNG\r\n\x1a\n"

    def chunk(kind: bytes, data: bytes) -> bytes:
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return signature + chunk(b"IHDR", ihdr) + chunk(b"IEND", b"")


def _fixture(tmp_path: Path) -> tuple[Path, dict, bytes]:
    """A one-slot repository with a prepared store frame."""
    root = tmp_path
    frame = "one--one--mobile--ru-RU"
    picture = _png(390, 844)
    digest = hashlib.sha256(picture).hexdigest()
    slot = {
        "id": "app-store/one",
        "store": "app-store",
        "file": "app-store/one--ru.png",
        "frame": frame,
        "viewport": "mobile",
        "locale": "ru-RU",
        "channel": "app-store-iphone-ru",
    }
    catalog = {
        "schema": 1,
        "stores": [{"id": store, "title": store} for store in contract.EXPECTED_STORES],
        "slots": [slot],
    }
    shot = {
        "sha256": digest,
        "width": 390,
        "height": 844,
        "capturedAt": "2026-12-07T00:00:00Z",
        "commit": "a" * 40,
        "screen": "one",
    }
    registry = {"assets": [{"channel": "app-store-iphone-ru", "sha256": "b" * 64}]}

    ss.write_json(root / contract.CATALOG_RELPATH, catalog)
    ss.write_json(root / ss.SHOT_REGISTRY_RELPATH / f"{frame}.json", shot)
    ss.write_json(root / contract.STORE_ASSETS_RELPATH, registry)
    (root / contract.SHOT_INDEX_RELPATH).write_text(
        contract.render_index([shot]), encoding="utf-8"
    )
    base = root / ss.BASE_IMAGES_RELPATH / f"{frame}.png"
    base.parent.mkdir(parents=True, exist_ok=True)
    base.write_bytes(picture)
    ss.prepare(root, None)
    return root, slot, picture


def test_pixel_digest_matches_the_shared_fixture(tmp_path: Path) -> None:
    """The TS writer and the Python gate must agree on one PNG byte stream."""
    from _store_screenshots_png import pixel_digest

    fixture = ss.read_json(
        ss.repo_root() / "end2end" / "shots" / "fixtures" / "pixel-digest.json"
    )
    path = tmp_path / "fixture.png"
    path.write_bytes(__import__("base64").b64decode(fixture["pngBase64"]))
    assert pixel_digest(path) == fixture["pixelDigest"]
    assert hashlib.sha256(path.read_bytes()).hexdigest() != fixture["pixelDigest"]


def test_prepare_writes_the_manifest_and_validate_passes(tmp_path: Path) -> None:
    root, slot, _ = _fixture(tmp_path)
    manifest = ss.read_json(root / ss.MANIFEST_RELPATH)
    assert manifest["source"] == "repo-baseline"
    assert [entry["id"] for entry in manifest["entries"]] == [slot["id"]]
    assert ss.validate(root) == []


def test_prepare_accepts_a_shots_run(tmp_path: Path) -> None:
    root, slot, _ = _fixture(tmp_path)
    run_dir = tmp_path / "run"
    run_dir.mkdir()
    picture = _png(400, 900)
    (run_dir / "frame.png").write_bytes(picture)
    ss.write_json(
        run_dir / "manifest.home.json",
        {
            "label": "store-refresh",
            "entries": [
                {
                    "scenario": "one",
                    "screen": "one",
                    "viewport": "mobile",
                    "locale": "ru-RU",
                    "file": "frame.png",
                    "capturedAt": "2026-12-07T01:00:00Z",
                    "commit": "a" * 40,
                }
            ],
        },
    )
    assert ss.prepare(root, [run_dir]) == 0
    manifest = ss.read_json(root / ss.MANIFEST_RELPATH)
    assert manifest["source"] == "harness-run"
    assert manifest["label"] == "store-refresh"
    assert (root / ss.STORE_DIR / slot["file"]).read_bytes() == picture
    assert manifest["entries"][0]["commit"] == "a" * 40


def test_a_run_from_another_commit_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _, _ = _fixture(tmp_path)
    run_dir = tmp_path / "old-run"
    run_dir.mkdir()
    (run_dir / "frame.png").write_bytes(_png(390, 844))
    ss.write_json(
        run_dir / "manifest.home.json",
        {
            "label": "old",
            "entries": [
                {
                    "scenario": "one",
                    "screen": "one",
                    "viewport": "mobile",
                    "locale": "ru-RU",
                    "file": "frame.png",
                    "capturedAt": "2026-11-01T00:00:00Z",
                    "commit": "e" * 40,
                }
            ],
        },
    )
    with pytest.raises(ValueError, match="not HEAD"):
        ss.prepare(root, [run_dir])


def _git_root(tmp_path: Path) -> Path:
    """A real git tree with a prepared two-slot carrier at its base commit."""
    root = tmp_path / "repo"
    frame_a = "one--one--mobile--ru-RU"
    frame_b = "two--two--mobile--ru-RU"
    picture = _png(390, 844)
    slots = [
        {
            "id": f"app-store/{name}",
            "store": "app-store",
            "file": f"app-store/{name}--ru.png",
            "frame": frame,
            "viewport": "mobile",
            "locale": "ru-RU",
            "channel": "app-store-iphone-ru",
        }
        for name, frame in (("one", frame_a), ("two", frame_b))
    ]
    ss.write_json(
        root / contract.CATALOG_RELPATH,
        {
            "schema": 1,
            "stores": [
                {"id": store, "title": store} for store in contract.EXPECTED_STORES
            ],
            "slots": slots,
        },
    )
    for frame in (frame_a, frame_b):
        ss.write_json(
            root / ss.SHOT_REGISTRY_RELPATH / f"{frame}.json",
            {
                "sha256": hashlib.sha256(picture).hexdigest(),
                "width": 390,
                "height": 844,
                "capturedAt": "2026-12-07T00:00:00Z",
                "commit": "a" * 40,
                "screen": frame.split("--")[1],
            },
        )
        base = root / ss.BASE_IMAGES_RELPATH / f"{frame}.png"
        base.parent.mkdir(parents=True, exist_ok=True)
        base.write_bytes(picture)
    ss.write_json(
        root / contract.STORE_ASSETS_RELPATH,
        {"assets": [{"channel": "app-store-iphone-ru", "sha256": "b" * 64}]},
    )
    ss.prepare(root, None)
    entries = [
        ss.read_json(root / ss.SHOT_REGISTRY_RELPATH / f"{frame}.json")
        for frame in (frame_a, frame_b)
    ]
    (root / contract.SHOT_INDEX_RELPATH).write_text(
        contract.render_index(entries), encoding="utf-8"
    )
    git = lambda *args: subprocess.run(  # noqa: E731
        ["git", "-C", str(root), *args], check=True, capture_output=True
    )
    git("init", "-q", "-b", "master")
    git("config", "user.name", "Proof Test")
    git("config", "user.email", "proof@test.local")
    git("add", "docs")
    git("commit", "-q", "-m", "base")
    return root


def test_prepare_with_proof_restores_unchanged_frames_from_the_base(
    tmp_path: Path,
) -> None:
    from _store_screenshots_png import pixel_digest as png_digest

    root = _git_root(tmp_path)
    frame_a = "one--one--mobile--ru-RU"
    frame_b = "two--two--mobile--ru-RU"
    baseline = ss.read_json(root / ss.MANIFEST_RELPATH)
    base_bytes = (root / ss.STORE_DIR / "app-store/one--ru.png").read_bytes()
    changed = _png(400, 900)
    run_dir = tmp_path / "run"
    run_dir.mkdir()
    (run_dir / "frame.png").write_bytes(changed)
    ss.write_json(
        run_dir / "manifest.home.json",
        {
            "label": "store-refresh",
            "entries": [
                {
                    "scenario": "two",
                    "screen": "two",
                    "viewport": "mobile",
                    "locale": "ru-RU",
                    "file": "frame.png",
                    "capturedAt": "2026-12-09T00:00:00Z",
                    "commit": "c" * 40,
                }
            ],
        },
    )
    ss.write_json(
        root / "proof.json",
        {
            "schema": 1,
            "scope": "partial",
            "captureCommit": "c" * 40,
            "baseCommit": "a" * 40,
            "capturedAt": "2026-12-09T00:00:00Z",
            "frames": {
                frame_a: {"changed": False, "pixelDigest": "d" * 64},
                frame_b: {
                    "changed": True,
                    "pixelDigest": png_digest(run_dir / "frame.png"),
                },
            },
        },
    )
    assert ss.prepare_with_proof(root, [run_dir], "proof.json", "HEAD") == 0
    assert (root / ss.STORE_DIR / "app-store/one--ru.png").read_bytes() == base_bytes
    assert (root / ss.STORE_DIR / "app-store/two--ru.png").read_bytes() == changed
    current = ss.read_json(root / ss.MANIFEST_RELPATH)
    assert current["entries"][0] == baseline["entries"][0]
    assert current["entries"][1]["commit"] == "c" * 40
    assert current["generatedAt"] == baseline["generatedAt"]
    assert current["source"] == baseline["source"]


def test_a_malformed_commit_is_found(tmp_path: Path) -> None:
    root, _, _ = _fixture(tmp_path)
    path = root / ss.MANIFEST_RELPATH
    manifest = ss.read_json(path)
    manifest["entries"][0]["commit"] = "short"
    ss.write_json(path, manifest)
    assert any("malformed capture commit" in issue for issue in ss.validate(root))


def test_a_commit_outside_the_shot_registry_is_found(tmp_path: Path) -> None:
    root, slot, _ = _fixture(tmp_path)
    path = root / ss.MANIFEST_RELPATH
    manifest = ss.read_json(path)
    manifest["entries"][0]["commit"] = "f" * 40
    ss.write_json(path, manifest)
    assert any(
        "capture commit differs from the shot registry" in issue
        for issue in ss.validate(root)
    )


def test_an_empty_run_is_refused(tmp_path: Path) -> None:
    root, _, _ = _fixture(tmp_path)
    empty = tmp_path / "empty-run"
    empty.mkdir()
    with pytest.raises(ValueError, match="at least one manifest"):
        ss.prepare(root, [empty])


def test_frame_drift_is_found(tmp_path: Path) -> None:
    root, slot, _ = _fixture(tmp_path)
    (root / ss.STORE_DIR / slot["file"]).write_bytes(_png(1280, 800))
    assert any("sha256 differs" in issue for issue in ss.validate(root))


def test_shot_registry_drift_is_found(tmp_path: Path) -> None:
    root, slot, _ = _fixture(tmp_path)
    path = root / ss.SHOT_REGISTRY_RELPATH / f"{slot['frame']}.json"
    shot = ss.read_json(path)
    shot["sha256"] = "c" * 64
    ss.write_json(path, shot)
    assert any(
        "drifted from the shots registry" in issue for issue in ss.validate(root)
    )


def test_legacy_asset_reuse_is_refused(tmp_path: Path) -> None:
    root, slot, picture = _fixture(tmp_path)
    registry = ss.read_json(root / contract.STORE_ASSETS_RELPATH)
    registry["assets"][0]["sha256"] = hashlib.sha256(picture).hexdigest()
    ss.write_json(root / contract.STORE_ASSETS_RELPATH, registry)
    assert any("legacy CDN asset" in issue for issue in ss.validate(root))


def test_absent_frame_is_found(tmp_path: Path) -> None:
    root, slot, _ = _fixture(tmp_path)
    (root / ss.STORE_DIR / slot["file"]).unlink()
    assert any("frame file is absent" in issue for issue in ss.validate(root))


def test_unknown_channel_is_found(tmp_path: Path) -> None:
    root, slot, _ = _fixture(tmp_path)
    catalog = ss.read_json(root / contract.CATALOG_RELPATH)
    catalog["slots"][0]["channel"] = "rustore"
    ss.write_json(root / contract.CATALOG_RELPATH, catalog)
    assert any("unknown registry channel" in issue for issue in ss.validate(root))


@pytest.mark.parametrize(
    ("changed", "expected"),
    [
        ([], []),
        (["docs/media/README.md"], []),
        (["origa_ui/src/pages/home.rs"], []),
        (["origa_ui/locales/ru.json"], []),
        (["origa_ui/input.css"], []),
        (["origa_ui/public/logo-32.png"], []),
        (["origa_ui/build.rs"], []),
        (["origa_ui/public/fonts/origa.woff2"], []),
        (["origa_ui/tests/some_test.rs"], []),
        (["origa_ui/AGENTS.md"], []),
        (["origa_ui/build_config.rs"], []),
        (["origa_ui/.stylelintrc.json"], []),
        (["origa_ui/.gitignore"], []),
        (
            ["origa_ui/src/pages/home.rs", ss.MANIFEST_RELPATH],
            ["manifest changed without refreshed store frames"],
        ),
        (
            ["docs/store-screenshots/app-store/one--ru.png"],
            ["store frames changed without a refreshed manifest"],
        ),
        (
            [ss.MANIFEST_RELPATH],
            ["manifest changed without refreshed store frames"],
        ),
        ([contract.CATALOG_RELPATH], []),
        (
            ["docs/store-screenshots/proofs/issue-2182.json"],
            [],
        ),
        (
            [
                ss.MANIFEST_RELPATH,
                "docs/store-screenshots/app-store/one--ru.png",
            ],
            [],
        ),
    ],
)
def test_pr_gate_decision_table(changed: list[str], expected: list[str]) -> None:
    assert ss.gate_issues(changed) == expected


def _commit_all(root: Path, message: str) -> str:
    subprocess.run(
        ["git", "-C", str(root), "add", "-A"], check=True, capture_output=True
    )
    subprocess.run(
        ["git", "-C", str(root), "commit", "-q", "-m", message],
        check=True,
        capture_output=True,
    )
    return subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()


def _write_proof(
    root: Path,
    base_commit: str,
    verdicts: dict[str, dict],
    scope: str = "partial",
    suffix: int | None = None,
) -> str:
    from _store_screenshots_proof import proof_relpath

    relpath = proof_relpath(2182, suffix)
    ss.write_json(
        root / relpath,
        {
            "schema": 1,
            "scope": scope,
            "captureCommit": "c" * 40,
            "baseCommit": base_commit,
            "capturedAt": "2026-12-09T00:00:00Z",
            "frames": verdicts,
        },
    )
    return relpath


def test_a_ui_change_without_a_proof_is_red(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    issues = contract.proof_issues(root, "HEAD", ["origa_ui/src/a.rs"], [])
    assert any("without exactly one proof" in issue for issue in issues)


def test_a_full_proof_without_changed_frames_is_green(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    base_commit = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    verdicts = {
        frame: {"changed": False, "pixelDigest": "d" * 64}
        for frame in ("one--one--mobile--ru-RU", "two--two--mobile--ru-RU")
    }
    relpath = _write_proof(root, base_commit, verdicts, scope="full")
    _commit_all(root, "proof")
    assert contract.proof_issues(root, "HEAD", [relpath], []) == []


def test_a_stale_changed_frame_is_red(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    base_commit = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    key = "one--one--mobile--ru-RU"
    relpath = _write_proof(
        root, base_commit, {key: {"changed": True, "pixelDigest": "d" * 64}}
    )
    _commit_all(root, "proof")
    (root / ss.STORE_DIR / "app-store/one--ru.png").write_bytes(_png(500, 900))
    _commit_all(root, "base moved")
    issues = contract.proof_issues(root, "HEAD", [relpath], [])
    assert any("base moved for changed frame" in issue for issue in issues)


def test_a_moved_unchanged_frame_only_asks_to_merge(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    base_commit = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    key = "one--one--mobile--ru-RU"
    relpath = _write_proof(
        root, base_commit, {key: {"changed": False, "pixelDigest": "d" * 64}}
    )
    _commit_all(root, "proof")
    (root / ss.STORE_DIR / "app-store/one--ru.png").write_bytes(_png(500, 900))
    _commit_all(root, "base moved")
    # An unmerged branch still holds the old frame while master moved on.
    (root / ss.STORE_DIR / "app-store/one--ru.png").write_bytes(_png(390, 844))
    issues = contract.proof_issues(root, "HEAD", [relpath], [])
    assert any("no recapture needed" in issue for issue in issues)


def test_an_old_proof_in_the_tree_is_ignored(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    base_commit = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    _write_proof(root, base_commit, {})
    _commit_all(root, "old proof")
    assert contract.proof_issues(root, "HEAD", ["origa_ui/src/a.rs"], []) == [
        "UI or store carrier changed without exactly one proof file (found 0)"
    ]


def test_partial_proof_does_not_cover_a_ui_change(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    relpath = _write_proof(root, base, {})
    _commit_all(root, "partial proof")
    issues = contract.proof_issues(root, "HEAD", [relpath, "origa_ui/src/a.rs"], [])
    assert any("scope=full" in issue for issue in issues)


def test_an_unverified_changed_slot_is_red(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    relpath = _write_proof(root, base, {})
    _commit_all(root, "partial proof")
    (root / ss.STORE_DIR / "app-store/one--ru.png").write_bytes(_png(500, 900))
    issues = contract.proof_issues(root, "HEAD", [relpath, ss.MANIFEST_RELPATH], [])
    assert any("changed without a verdict" in issue for issue in issues)


def test_a_registry_only_pr_is_green(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    issues = contract.proof_issues(root, "HEAD", ["docs/ui-screenshots/README.md"], [])
    assert issues == []


def test_a_tool_only_pr_is_green(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    assert (
        contract.proof_issues(
            root, "HEAD", ["end2end/shots/proof.ts", "scripts/store_screenshots.py"], []
        )
        == []
    )


def test_a_changed_registry_png_of_an_unchanged_frame_is_red(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    key = "one--one--mobile--ru-RU"
    relpath = _write_proof(
        root, base, {key: {"changed": False, "pixelDigest": "d" * 64}}, scope="full"
    )
    _commit_all(root, "proof")
    (root / ss.BASE_IMAGES_RELPATH / f"{key}.png").write_bytes(_png(500, 900))
    issues = contract.proof_issues(root, "HEAD", [relpath], [])
    assert any("images/" in issue for issue in issues)


def test_an_incomplete_full_proof_is_red(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    relpath = _write_proof(root, base, {}, scope="full")
    _commit_all(root, "proof")
    issues = contract.proof_issues(root, "HEAD", [relpath], [])
    assert any("no verdict for frame" in issue for issue in issues)


def test_a_capture_at_the_base_commit_is_red(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    relpath = "docs/store-screenshots/proofs/issue-2182.json"
    ss.write_json(
        root / relpath,
        {
            "schema": 1,
            "scope": "full",
            "captureCommit": base,
            "baseCommit": base,
            "capturedAt": "2026-12-10T00:00:00Z",
            "frames": {},
        },
    )
    _commit_all(root, "proof")
    issues = contract.proof_issues(root, "HEAD", [relpath], [])
    assert any("no new capture" in issue for issue in issues)


def test_the_store_readme_can_be_edited(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    assert (
        contract.proof_issues(root, "HEAD", [contract.STORE_README_RELPATH], []) == []
    )


def test_an_old_proof_can_be_deleted(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    issues = contract.proof_issues(
        root, "HEAD", [], ["docs/store-screenshots/proofs/issue-2108.json"]
    )
    assert issues == []


def test_a_merged_base_with_a_moved_unchanged_frame_is_green(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    verdicts = {
        frame: {"changed": False, "pixelDigest": "d" * 64}
        for frame in ("one--one--mobile--ru-RU", "two--two--mobile--ru-RU")
    }
    relpath = _write_proof(root, base, verdicts, scope="full")
    _commit_all(root, "proof")
    # Master moves a frame; the branch has already merged it.
    (root / ss.STORE_DIR / "app-store/one--ru.png").write_bytes(_png(500, 900))
    _commit_all(root, "master moved")
    assert contract.proof_issues(root, "HEAD", [relpath], []) == []


def test_prepare_with_a_partial_proof_restores_slots_without_verdicts(
    tmp_path: Path,
) -> None:
    root = _git_root(tmp_path)
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    baseline = ss.read_json(root / ss.MANIFEST_RELPATH)
    key = "one--one--mobile--ru-RU"
    relpath = _write_proof(
        root, base, {key: {"changed": False, "pixelDigest": "d" * 64}}
    )
    assert ss.prepare_with_proof(root, [], relpath, "HEAD") == 0
    current = ss.read_json(root / ss.MANIFEST_RELPATH)
    assert current["entries"] == baseline["entries"]
    assert (root / ss.STORE_DIR / "app-store/one--ru.png").read_bytes() == (
        root / ss.BASE_IMAGES_RELPATH / f"{key}.png"
    ).read_bytes()


def test_prepare_with_an_empty_run_directory_is_refused(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    relpath = _write_proof(root, base, {})
    empty = tmp_path / "empty"
    empty.mkdir()
    with pytest.raises(ValueError, match="at least one manifest"):
        ss.prepare_with_proof(root, [empty], relpath, "HEAD")


def test_index_drift_is_found(tmp_path: Path) -> None:
    root, _, _ = _fixture(tmp_path)
    (root / contract.SHOT_INDEX_RELPATH).write_text("broken", encoding="utf-8")
    assert any("index differs" in issue for issue in ss.validate(root))


def test_a_new_frame_without_a_base_file_is_allowed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from _store_screenshots_png import pixel_digest as png_digest

    root = _git_root(tmp_path)
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    capture = "c" * 40
    new_key = "new--new--desktop--ru-RU"
    catalog = ss.read_json(root / contract.CATALOG_RELPATH)
    catalog["slots"].append(
        {
            "id": "app-store/new",
            "store": "app-store",
            "file": "app-store/new--ru.png",
            "frame": new_key,
            "viewport": "desktop",
            "locale": "ru-RU",
            "channel": "app-store-iphone-ru",
        }
    )
    ss.write_json(root / contract.CATALOG_RELPATH, catalog)
    png = _png(1280, 800)
    ss.write_json(
        root / ss.SHOT_REGISTRY_RELPATH / f"{new_key}.json",
        {
            "commit": capture,
            "screen": "new",
            "sha256": hashlib.sha256(png).hexdigest(),
            "width": 1280,
            "height": 800,
            "capturedAt": "2026-12-10T00:00:00Z",
        },
    )
    target = root / ss.STORE_DIR / "app-store/new--ru.png"
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(png)
    image = root / ss.BASE_IMAGES_RELPATH / f"{new_key}.png"
    image.parent.mkdir(parents=True, exist_ok=True)
    image.write_bytes(png)
    manifest = ss.read_json(root / ss.MANIFEST_RELPATH)
    manifest["entries"].append(
        {
            "id": "app-store/new",
            "store": "app-store",
            "file": "app-store/new--ru.png",
            "sha256": hashlib.sha256(png).hexdigest(),
            "bytes": len(png),
            "width": 1280,
            "height": 800,
            "frame": new_key,
            "viewport": "desktop",
            "locale": "ru-RU",
            "channel": "app-store-iphone-ru",
            "proof": "stamped",
            "capturedAt": "2026-12-10T00:00:00Z",
            "commit": capture,
        }
    )
    ss.write_json(root / ss.MANIFEST_RELPATH, manifest)
    relpath = _write_proof(
        root,
        base,
        {
            "one--one--mobile--ru-RU": {"changed": False, "pixelDigest": "d" * 64},
            "two--two--mobile--ru-RU": {"changed": False, "pixelDigest": "d" * 64},
            new_key: {"changed": True, "pixelDigest": png_digest(target)},
        },
        scope="full",
    )
    monkeypatch.setattr(
        contract, "read_proof", lambda path: {"commit": capture, "screen": "new"}
    )
    assert contract.proof_issues(root, "HEAD", [relpath], []) == []


def _git_tree_with_proof(tmp_path: Path) -> tuple[Path, str, str]:
    root = _git_root(tmp_path)
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    verdicts = {
        frame: {"changed": False, "pixelDigest": "d" * 64}
        for frame in ("one--one--mobile--ru-RU", "two--two--mobile--ru-RU")
    }
    relpath = _write_proof(root, base, verdicts, scope="full")
    commit = _commit_all(root, "proof")
    return root, relpath, commit


def test_check_accepts_a_pr_that_only_deletes_an_old_proof(tmp_path: Path) -> None:
    root, relpath, base = _git_tree_with_proof(tmp_path)
    (root / relpath).unlink()
    _commit_all(root, "remove old proof")
    assert ss.check(root, base) == []


def test_check_accepts_a_ui_pr_with_a_new_proof_after_an_old_one_is_deleted(
    tmp_path: Path,
) -> None:
    root, old, base = _git_tree_with_proof(tmp_path)
    (root / old).unlink()
    verdicts = {
        frame: {"changed": False, "pixelDigest": "d" * 64}
        for frame in ("one--one--mobile--ru-RU", "two--two--mobile--ru-RU")
    }
    new = _write_proof(root, base, verdicts, scope="full", suffix=2)
    (root / "origa_ui").mkdir(exist_ok=True)
    (root / "origa_ui/src.rs").write_text("// ui\n", encoding="utf-8")
    _commit_all(root, "ui change with proof")
    assert ss.check(root, base) == []
    assert new != old


def test_check_rejects_an_unverified_slot_with_a_changed_registry_image(
    tmp_path: Path,
) -> None:
    root = _git_root(tmp_path)
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    key = "two--two--mobile--ru-RU"
    _write_proof(
        root,
        base,
        {"one--one--mobile--ru-RU": {"changed": False, "pixelDigest": "d" * 64}},
        scope="partial",
    )
    (root / ss.BASE_IMAGES_RELPATH / f"{key}.png").write_bytes(_png(500, 900))
    _commit_all(root, "partial proof and a stray registry image")
    issues = ss.check(root, base)
    assert any("changed without a verdict" in issue for issue in issues)


def test_the_changed_frame_block_is_checked(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = _git_root(tmp_path)
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    key = "one--one--mobile--ru-RU"
    capture = "c" * 40
    png = _png(500, 900)
    target = root / ss.STORE_DIR / "app-store/one--ru.png"
    target.write_bytes(png)
    image = root / ss.BASE_IMAGES_RELPATH / f"{key}.png"
    image.write_bytes(png)
    shot_path = root / ss.SHOT_REGISTRY_RELPATH / f"{key}.json"
    shot = ss.read_json(shot_path)
    shot.update(
        {
            "commit": capture,
            "sha256": hashlib.sha256(png).hexdigest(),
            "width": 500,
            "height": 900,
        }
    )
    ss.write_json(shot_path, shot)
    manifest = ss.read_json(root / ss.MANIFEST_RELPATH)
    entry = manifest["entries"][0]
    entry.update(
        {
            "commit": capture,
            "sha256": hashlib.sha256(png).hexdigest(),
            "bytes": len(png),
            "width": 500,
            "height": 900,
        }
    )
    ss.write_json(root / ss.MANIFEST_RELPATH, manifest)
    relpath = _write_proof(
        root,
        base,
        {key: {"changed": True, "pixelDigest": hashlib.sha256(png).hexdigest()}},
        scope="partial",
    )
    monkeypatch.setattr(
        contract, "read_proof", lambda path: {"commit": capture, "screen": "one"}
    )
    assert contract.proof_issues(root, "HEAD", [relpath], []) == []

    image.write_bytes(_png(501, 900))
    assert any(
        "tracked image" in issue
        for issue in contract.proof_issues(root, "HEAD", [relpath], [])
    )
    image.write_bytes(png)
    shot["commit"] = "e" * 40
    ss.write_json(shot_path, shot)
    assert any(
        "registry entry" in issue
        for issue in contract.proof_issues(root, "HEAD", [relpath], [])
    )
    shot["commit"] = capture
    ss.write_json(shot_path, shot)
    manifest["entries"][0]["commit"] = "e" * 40
    ss.write_json(root / ss.MANIFEST_RELPATH, manifest)
    assert any(
        "manifest entry" in issue
        for issue in contract.proof_issues(root, "HEAD", [relpath], [])
    )
    manifest["entries"][0]["commit"] = capture
    ss.write_json(root / ss.MANIFEST_RELPATH, manifest)
    target.write_bytes(_png(502, 900))
    assert any(
        "pixelDigest" in issue
        for issue in contract.proof_issues(root, "HEAD", [relpath], [])
    )
    target.write_bytes(png)
    assert contract.proof_issues(root, "HEAD", [relpath], []) == []


def test_invalid_proof_scope_is_a_loud_error(tmp_path: Path) -> None:
    from _store_screenshots_proof import read_proof_file

    path = tmp_path / "proof.json"
    ss.write_json(
        path,
        {
            "schema": 1,
            "scope": "wrong",
            "captureCommit": "c" * 40,
            "baseCommit": "a" * 40,
            "capturedAt": "2026-12-10T00:00:00Z",
            "frames": {},
        },
    )
    with pytest.raises(ValueError, match="invalid proof"):
        read_proof_file(path)


def _extra_frame(root: Path, key: str = "extra--extra--desktop--ru-RU") -> dict:
    shot = {
        "schema": 1,
        "scenario": "extra",
        "screen": "extra",
        "route": "/extra",
        "viewport": "desktop",
        "locale": "ru-RU",
        "width": 1280,
        "height": 800,
        "fullPage": False,
        "bytes": len(_png(1280, 800)),
        "sha256": hashlib.sha256(_png(1280, 800)).hexdigest(),
        "capturedAt": "2026-12-07T00:00:00Z",
        "commit": "a" * 40,
        "baseURL": "http://localhost:1420",
        "cdnBaseUrl": "http://localhost:8080",
        "url": None,
        "uploadedSha256": None,
        "uploadedAt": None,
    }
    ss.write_json(root / ss.SHOT_REGISTRY_RELPATH / f"{key}.json", shot)
    image = root / ss.BASE_IMAGES_RELPATH / f"{key}.png"
    image.parent.mkdir(parents=True, exist_ok=True)
    image.write_bytes(_png(1280, 800))
    shots_dir = root / ss.SHOT_REGISTRY_RELPATH
    entries = [ss.read_json(p) for p in sorted(shots_dir.glob("*.json"))]
    (root / contract.SHOT_INDEX_RELPATH).write_text(
        contract.render_index(entries), encoding="utf-8"
    )
    return shot


def test_check_catches_a_rewritten_slotless_frame(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    _extra_frame(root)
    base = _commit_all(root, "add slotless frame")
    key = "extra--extra--desktop--ru-RU"
    verdicts = {
        frame: {"changed": False, "pixelDigest": "d" * 64}
        for frame in (
            "one--one--mobile--ru-RU",
            "two--two--mobile--ru-RU",
            key,
        )
    }
    _write_proof(root, base, verdicts, scope="full")
    _commit_all(root, "proof")
    (root / ss.BASE_IMAGES_RELPATH / f"{key}.png").write_bytes(_png(500, 900))
    _commit_all(root, "rewrite slotless image")
    issues = ss.check(root, base)
    assert any(f"frame {key}" in issue and "differs" in issue for issue in issues)


def test_check_catches_a_slotless_registry_entry_change(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    _extra_frame(root)
    base = _commit_all(root, "add slotless frame")
    key = "extra--extra--desktop--ru-RU"
    capture = "c" * 40
    verdicts = {
        frame: {"changed": False, "pixelDigest": "d" * 64}
        for frame in ("one--one--mobile--ru-RU", "two--two--mobile--ru-RU")
    }
    verdicts[key] = {
        "changed": True,
        "pixelDigest": hashlib.sha256(_png(1280, 800)).hexdigest(),
    }
    _write_proof(root, base, verdicts, scope="full")
    _commit_all(root, "proof without slotless files")
    issues = ss.check(root, base)
    assert any(f"frame {key}" in issue for issue in issues)
    assert capture != base


def test_a_changed_registry_entry_of_an_unchanged_frame_is_red(
    tmp_path: Path,
) -> None:
    root = _git_root(tmp_path)
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    key = "one--one--mobile--ru-RU"
    relpath = _write_proof(
        root,
        base,
        {key: {"changed": False, "pixelDigest": "d" * 64}},
        scope="full",
    )
    _commit_all(root, "proof")
    shot_path = root / ss.SHOT_REGISTRY_RELPATH / f"{key}.json"
    shot = ss.read_json(shot_path)
    shot["capturedAt"] = "2026-12-10T00:00:00Z"
    ss.write_json(shot_path, shot)
    issues = contract.proof_issues(root, "HEAD", [relpath], [])
    assert any("shots/" in issue and "differs" in issue for issue in issues)


def test_an_unknown_proof_base_commit_is_a_named_error(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    relpath = _write_proof(root, "b" * 40, {})
    with pytest.raises(ValueError, match="not in this checkout"):
        contract.proof_issues(root, "HEAD", [relpath], [])


def test_deleting_registry_files_is_loud(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    issues = contract.proof_issues(
        root,
        "HEAD",
        [],
        [
            "docs/ui-screenshots/images/one--one--mobile--ru-RU.png",
            "docs/ui-screenshots/shots/one--one--mobile--ru-RU.json",
        ],
    )
    assert len([i for i in issues if "deletion" in i]) == 2


def test_a_changed_manifest_entry_of_an_unchanged_frame_is_red(
    tmp_path: Path,
) -> None:
    root = _git_root(tmp_path)
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    key = "one--one--mobile--ru-RU"
    relpath = _write_proof(
        root,
        base,
        {key: {"changed": False, "pixelDigest": "d" * 64}},
        scope="full",
    )
    _commit_all(root, "proof")
    manifest = ss.read_json(root / ss.MANIFEST_RELPATH)
    manifest["entries"][0]["capturedAt"] = "2026-12-11T00:00:00Z"
    ss.write_json(root / ss.MANIFEST_RELPATH, manifest)
    issues = contract.proof_issues(root, "HEAD", [relpath], [])
    assert any("unchanged manifest entry" in issue for issue in issues)


def test_an_unverified_slot_with_a_moved_base_asks_to_merge(
    tmp_path: Path,
) -> None:
    root = _git_root(tmp_path)
    git = lambda *args: subprocess.run(  # noqa: E731
        ["git", "-C", str(root), *args], check=True, capture_output=True
    )
    base_commit = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    relpath = _write_proof(
        root,
        base_commit,
        {"one--one--mobile--ru-RU": {"changed": False, "pixelDigest": "d" * 64}},
        scope="partial",
    )
    _commit_all(root, "partial proof")
    git("checkout", "-q", "-b", "movedbase", base_commit)
    (root / ss.STORE_DIR / "app-store/two--ru.png").write_bytes(_png(500, 900))
    _commit_all(root, "master moves two")
    git("checkout", "-q", "master")
    issues = contract.proof_issues(root, "movedbase", [relpath], [])
    assert any("base moved for frame" in issue for issue in issues)
    assert not any("changed without a verdict" in issue for issue in issues)


def test_check_catches_a_rewritten_slotless_registry_entry(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    _extra_frame(root)
    base = _commit_all(root, "add slotless frame")
    key = "extra--extra--desktop--ru-RU"
    verdicts = {
        frame: {"changed": False, "pixelDigest": "d" * 64}
        for frame in (
            "one--one--mobile--ru-RU",
            "two--two--mobile--ru-RU",
            key,
        )
    }
    _write_proof(root, base, verdicts, scope="full")
    _commit_all(root, "proof")
    shot_path = root / ss.SHOT_REGISTRY_RELPATH / f"{key}.json"
    shot = ss.read_json(shot_path)
    shot["capturedAt"] = "2026-12-12T00:00:00Z"
    ss.write_json(shot_path, shot)
    _commit_all(root, "rewrite slotless registry entry")
    issues = ss.check(root, base)
    assert any(
        f"frame {key}" in issue and "shots/" in issue and "differs" in issue
        for issue in issues
    )


def test_a_slotless_changed_frame_digest_is_checked(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    _extra_frame(root)
    base = _commit_all(root, "add slotless frame")
    key = "extra--extra--desktop--ru-RU"
    capture = "c" * 40
    shot_path = root / ss.SHOT_REGISTRY_RELPATH / f"{key}.json"
    shot = ss.read_json(shot_path)
    shot["commit"] = capture
    ss.write_json(shot_path, shot)
    verdicts = {
        frame: {"changed": False, "pixelDigest": "d" * 64}
        for frame in ("one--one--mobile--ru-RU", "two--two--mobile--ru-RU")
    }
    verdicts[key] = {
        "changed": True,
        "pixelDigest": hashlib.sha256(_png(1280, 800)).hexdigest(),
    }
    relpath = _write_proof(root, base, verdicts, scope="full")
    (root / ss.BASE_IMAGES_RELPATH / f"{key}.png").write_bytes(_png(500, 900))
    issues = contract.proof_issues(root, "HEAD", [relpath], [])
    assert any(f"frame {key}" in issue and "pixelDigest" in issue for issue in issues)
    assert not any("registry entry is not from" in issue for issue in issues)


def test_a_deleted_frame_is_loud(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    issues = contract.proof_issues(
        root, "HEAD", [], ["docs/store-screenshots/app-store/one--ru.png"]
    )
    assert any("deletion" in issue for issue in issues)


def test_a_git_failure_is_not_read_as_an_absent_base(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import subprocess

    import _store_screenshots_git as sgit

    def fail(*args: object, **kwargs: object) -> object:
        raise subprocess.CalledProcessError(128, "git show", stderr="fatal: bad object")

    monkeypatch.setattr(sgit.subprocess, "run", fail)
    with pytest.raises(subprocess.CalledProcessError):
        sgit.git_show_json(Path("/tmp"), "bad-ref", ss.MANIFEST_RELPATH)


def test_a_bad_ref_is_a_git_error_not_an_absent_file(tmp_path: Path) -> None:
    import _store_screenshots_git as sgit

    with pytest.raises(subprocess.CalledProcessError):
        sgit.git_show_json(tmp_path, "origin/master", ss.MANIFEST_RELPATH)


def test_the_tracked_store_folder_is_valid() -> None:
    """The real carrier must stay consistent after any merge."""
    assert ss.validate(ss.repo_root()) == []
