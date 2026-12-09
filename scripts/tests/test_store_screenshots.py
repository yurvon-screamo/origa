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

    ss.write_json(root / ss.CATALOG_RELPATH, catalog)
    ss.write_json(root / ss.SHOT_REGISTRY_RELPATH / f"{frame}.json", shot)
    ss.write_json(root / contract.STORE_ASSETS_RELPATH, registry)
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
        root / ss.CATALOG_RELPATH,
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
    catalog = ss.read_json(root / ss.CATALOG_RELPATH)
    catalog["slots"][0]["channel"] = "rustore"
    ss.write_json(root / ss.CATALOG_RELPATH, catalog)
    assert any("unknown registry channel" in issue for issue in ss.validate(root))


@pytest.mark.parametrize(
    ("changed", "expected"),
    [
        ([], []),
        (["docs/media/README.md"], []),
        (
            ["origa_ui/src/pages/home.rs"],
            [
                "UI code changed without a store manifest refresh",
                "UI code changed without refreshed store frames",
            ],
        ),
        (
            ["origa_ui/locales/ru.json"],
            [
                "UI code changed without a store manifest refresh",
                "UI code changed without refreshed store frames",
            ],
        ),
        (
            ["origa_ui/input.css"],
            [
                "UI code changed without a store manifest refresh",
                "UI code changed without refreshed store frames",
            ],
        ),
        (
            ["origa_ui/public/logo-32.png"],
            [
                "UI code changed without a store manifest refresh",
                "UI code changed without refreshed store frames",
            ],
        ),
        (
            ["origa_ui/build.rs"],
            [
                "UI code changed without a store manifest refresh",
                "UI code changed without refreshed store frames",
            ],
        ),
        (
            ["origa_ui/public/fonts/origa.woff2"],
            [
                "UI code changed without a store manifest refresh",
                "UI code changed without refreshed store frames",
            ],
        ),
        (["origa_ui/tests/some_test.rs"], []),
        (["origa_ui/AGENTS.md"], []),
        (["origa_ui/build_config.rs"], []),
        (["origa_ui/.stylelintrc.json"], []),
        (["origa_ui/.gitignore"], []),
        (
            ["origa_ui/src/pages/home.rs", ss.MANIFEST_RELPATH],
            [
                "UI code changed without refreshed store frames",
                "manifest changed without refreshed store frames",
            ],
        ),
        (
            ["docs/store-screenshots/app-store/one--ru.png"],
            ["store frames changed without a refreshed manifest"],
        ),
        (
            [ss.MANIFEST_RELPATH],
            ["manifest changed without refreshed store frames"],
        ),
        (
            [ss.CATALOG_RELPATH],
            ["catalog changed without a refreshed manifest"],
        ),
        (
            [
                "origa_ui/src/pages/home.rs",
                ss.MANIFEST_RELPATH,
                "docs/store-screenshots/app-store/one--ru.png",
            ],
            [],
        ),
    ],
)
def test_pr_gate_decision_table(changed: list[str], expected: list[str]) -> None:
    assert ss.gate_issues(changed) == expected


def test_a_ui_change_refreshes_every_slot(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, slot, _ = _fixture(tmp_path)
    base = ss.read_json(root / ss.MANIFEST_RELPATH)
    monkeypatch.setattr(contract, "git_show_json", lambda root_, ref, path: base)
    assert contract.refresh_issues(root, "origin/master", ["origa_ui/src/a.rs"]) == [
        f"slot {slot['id']}: capture commit not refreshed in this PR"
    ]
    assert contract.refresh_issues(root, "origin/master", []) == []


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
