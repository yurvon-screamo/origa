"""Guards for the store screenshot folder (task #1778).

The folder is a local carrier of baseline frames. A frame without a manifest
row is not proof, and a frame copied from a legacy CDN asset is not a fresh
capture. The PR gate is a pure decision table over changed paths; it is
tested here without running git.
"""

from __future__ import annotations

import hashlib
import sys
import struct
import subprocess
import zlib
from pathlib import Path

import pytest

import _store_screenshots_contract as contract
import store_screenshots as ss
import _store_screenshots_b as _ss_b


def _patch_contract(monkeypatch, name, value):
    """Patch a contract name wherever the split modules look it up."""
    monkeypatch.setattr(contract, name, value)
    for mod in list(sys.modules.values()):
        if (
            mod is not None
            and getattr(mod, "__name__", "").startswith("_store_screenshots_contract")
            and hasattr(mod, name)
        ):
            monkeypatch.setattr(mod, name, value)


@pytest.fixture(autouse=True)
def _git_facts(monkeypatch: pytest.MonkeyPatch) -> None:
    """A tmp fixture is not a git tree: pin the two tree-dependent facts."""
    monkeypatch.setattr(ss, "head_commit", lambda root: "a" * 40)
    monkeypatch.setattr(_ss_b, "head_commit", lambda root: "a" * 40)


def _png(width: int, height: int) -> bytes:
    """A minimal PNG with a real IHDR — enough for the size contract."""
    signature = b"\x89PNG\r\n\x1a\n"

    def chunk(kind: bytes, data: bytes) -> bytes:
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return signature + chunk(b"IHDR", ihdr) + chunk(b"IEND", b"")


def _stamped(png: bytes, commit: str, screen: str) -> bytes:
    """Insert the origa-proof tEXt chunk before IEND (harness stamp)."""
    import json as _json

    payload = (
        b"origa-proof\x00"
        + _json.dumps(
            {"schema": 1, "commit": commit, "screen": screen}, separators=(",", ":")
        ).encode()
    )
    body = b"tEXt" + payload
    chunk = struct.pack(">I", len(payload)) + body + struct.pack(">I", zlib.crc32(body))
    return png[:-12] + chunk + png[-12:]


def _frame_path(root: Path, key: str) -> Path:
    scenario = key.split("--")[0]
    return root / contract.FEATURES_RELPATH / scenario / "screenshots" / f"{key}.png"


def _write_frame(root: Path, key: str, png: bytes, commit: str, screen: str) -> Path:
    path = _frame_path(root, key)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(_stamped(png, commit, screen))
    return path


def _fixture(tmp_path: Path) -> tuple[Path, dict, bytes]:
    """A one-slot repository with a prepared store frame."""
    root = tmp_path
    frame = "one--one--mobile--ru-RU"
    picture = _png(390, 844)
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
    registry = {"assets": [{"channel": "app-store-iphone-ru", "sha256": "b" * 64}]}

    ss.write_json(root / contract.CATALOG_RELPATH, catalog)
    ss.write_json(root / contract.STORE_ASSETS_RELPATH, registry)
    _write_frame(root, frame, picture, "a" * 40, "one")
    _write_fragment(
        root,
        slot["id"],
        {
            "id": slot["id"],
            "capturedAt": "2026-12-07T00:00:00Z",
            "commit": "a" * 40,
        },
    )
    ss.prepare(root, None)
    return root, slot, _stamped(picture, "a" * 40, "one")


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


def _fragment_path(root: Path, slot_id: str) -> Path:
    return root / contract.fragment_relpath(slot_id)


def _read_fragment(root: Path, slot_id: str) -> dict:
    return ss.read_json(_fragment_path(root, slot_id))


def _write_fragment(root: Path, slot_id: str, entry: dict) -> None:
    ss.write_json(_fragment_path(root, slot_id), entry)


def test_prepare_writes_fragments_and_validate_passes(tmp_path: Path) -> None:
    root, slot, _ = _fixture(tmp_path)
    assert not (root / ss.MANIFEST_RELPATH).exists()
    entry = _read_fragment(root, slot["id"])
    assert entry["id"] == slot["id"]
    assert set(entry.keys()) == set(contract.FRAGMENT_FIELDS)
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
    assert not (root / ss.MANIFEST_RELPATH).exists()
    assert (root / ss.STORE_DIR / slot["file"]).read_bytes() == picture
    assert _read_fragment(root, slot["id"])["commit"] == "a" * 40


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
        _write_frame(root, frame, picture, "a" * 40, frame.split("--")[1])
    ss.write_json(
        root / contract.STORE_ASSETS_RELPATH,
        {"assets": [{"channel": "app-store-iphone-ru", "sha256": "b" * 64}]},
    )
    for slot in slots:
        _write_fragment(
            root,
            slot["id"],
            {
                "id": slot["id"],
                "capturedAt": "2026-12-07T00:00:00Z",
                "commit": "a" * 40,
            },
        )
    ss.prepare(root, None)
    git = lambda *args: subprocess.run(  # noqa: E731
        ["git", "-C", str(root), *args], check=True, capture_output=True
    )
    git("init", "-q", "-b", "master")
    git("config", "user.name", "Proof Test")
    git("config", "user.email", "proof@test.local")
    git("add", "docs", "end2end")
    git("commit", "-q", "-m", "base")
    # The reproducibility gate (task #2306) reads the manifest commit as a
    # real tree: point the carrier at the base commit just created.
    anchor = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    for frame in (frame_a, frame_b):
        _write_frame(root, frame, picture, anchor, frame.split("--")[1])
    ss.prepare(root, None)
    git("add", "docs", "end2end")
    git("commit", "-q", "-m", "anchor")
    return root


def test_prepare_with_proof_restores_unchanged_frames_from_the_base(
    tmp_path: Path,
) -> None:
    from _store_screenshots_png import pixel_digest as png_digest

    root = _git_root(tmp_path)
    frame_a = "one--one--mobile--ru-RU"
    frame_b = "two--two--mobile--ru-RU"
    baseline = ss.read_manifest_entries(root)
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
    assert not (root / ss.MANIFEST_RELPATH).exists()
    current = ss.read_manifest_entries(root)
    assert current["app-store/one"] == baseline["app-store/one"]
    assert current["app-store/two"]["commit"] == "c" * 40


def test_a_malformed_commit_is_found(tmp_path: Path) -> None:
    root, slot, _ = _fixture(tmp_path)
    entry = _read_fragment(root, slot["id"])
    entry["commit"] = "short"
    _write_fragment(root, slot["id"], entry)
    assert any("malformed capture commit" in issue for issue in ss.validate(root))


def test_a_commit_outside_the_frame_stamp_is_found(tmp_path: Path) -> None:
    root, slot, _ = _fixture(tmp_path)
    entry = _read_fragment(root, slot["id"])
    entry["commit"] = "f" * 40
    _write_fragment(root, slot["id"], entry)
    assert any(
        "capture commit differs from the documentation frame stamp" in issue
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


def test_documentation_frame_drift_is_found(tmp_path: Path) -> None:
    root, slot, _ = _fixture(tmp_path)
    _write_frame(root, slot["frame"], _png(390, 900), "a" * 40, "one")
    assert any(
        "drifted from the documentation frame" in issue for issue in ss.validate(root)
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


def test_gate_issues_clean_on_a_synced_tree(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    assert ss.gate_issues(root, "HEAD") == []


def test_gate_issues_flags_a_fragment_without_a_frame(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    entry = _read_fragment(root, "app-store/one")
    entry["capturedAt"] = "2026-12-11T00:00:00Z"
    _write_fragment(root, "app-store/one", entry)
    assert ss.gate_issues(root, "HEAD") == [
        "slot app-store/one: manifest fragment changed without a refreshed frame"
    ]


def test_gate_issues_flags_a_frame_without_a_fragment(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    (root / ss.STORE_DIR / "app-store/one--ru.png").write_bytes(_png(500, 900))
    assert ss.gate_issues(root, "HEAD") == [
        "slot app-store/one: store frame changed without a refreshed fragment"
    ]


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


def _base_frame_digest(root: Path, base_commit: str, key: str) -> str:
    """Pixel digest of the frame at `base_commit`, as a real capture writes."""
    from _store_screenshots_git import git_show_bytes, object_present
    from _store_screenshots_png import EMPTY_DIGEST, pixel_digest_bytes

    if not object_present(root, base_commit):
        return EMPTY_DIGEST
    relpath = contract.frame_relpath(root, key)
    data = git_show_bytes(root, base_commit, relpath)
    if data is None:
        data = git_show_bytes(
            root, base_commit, f"docs/ui-screenshots/images/{Path(relpath).name}"
        )
    return pixel_digest_bytes(data) if data is not None else EMPTY_DIGEST


def _write_proof(
    root: Path,
    base_commit: str,
    verdicts: dict[str, dict],
    scope: str = "partial",
    suffix: int | None = None,
) -> str:
    """Write a schema 2 proof (the only shape a touched proof may take)."""
    from _store_screenshots_proof import proof_relpath

    relpath = proof_relpath(2182, suffix)
    frames = {
        key: {
            "changed": verdict["changed"],
            "pixelDigest": verdict["pixelDigest"],
            "basePixelDigest": verdict.get(
                "basePixelDigest", _base_frame_digest(root, base_commit, key)
            ),
            "captureCommit": verdict.get("captureCommit", "c" * 40),
            "baseCommit": verdict.get("baseCommit", base_commit),
            "capturedAt": verdict.get("capturedAt", "2026-12-09T00:00:00Z"),
        }
        for key, verdict in verdicts.items()
    }
    ss.write_json(
        root / relpath,
        {
            "schema": 2,
            "scope": scope,
            "capturedAt": "2026-12-09T00:00:00Z",
            "frames": frames,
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
    issues = contract.proof_issues(
        root, "HEAD", [relpath, contract.fragment_relpath("app-store/one")], []
    )
    assert any("changed without a verdict" in issue for issue in issues)


def test_a_documentation_only_pr_is_green(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    issues = contract.proof_issues(
        root, "HEAD", ["end2end/documentation/inventory.toml"], []
    )
    assert issues == []


def test_a_tool_only_pr_is_green(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    assert (
        contract.proof_issues(
            root, "HEAD", ["end2end/shots/proof.ts", "scripts/store_screenshots.py"], []
        )
        == []
    )


def test_a_changed_documentation_png_of_an_unchanged_frame_is_red(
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
        root, base, {key: {"changed": False, "pixelDigest": "d" * 64}}, scope="full"
    )
    _commit_all(root, "proof")
    _frame_path(root, key).write_bytes(_png(500, 900))
    issues = contract.proof_issues(root, "HEAD", [relpath], [])
    assert any("screenshots/" in issue for issue in issues)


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
    baseline = ss.read_manifest_entries(root)
    key = "one--one--mobile--ru-RU"
    relpath = _write_proof(
        root, base, {key: {"changed": False, "pixelDigest": "d" * 64}}
    )
    assert ss.prepare_with_proof(root, [], relpath, "HEAD") == 0
    assert ss.read_manifest_entries(root) == baseline
    assert (root / ss.STORE_DIR / "app-store/one--ru.png").read_bytes() == (
        _frame_path(root, key)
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
    stamped = _stamped(png, capture, "new")
    _write_frame(root, new_key, png, capture, "new")
    target = root / ss.STORE_DIR / "app-store/new--ru.png"
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(stamped)
    _write_fragment(
        root,
        "app-store/new",
        {
            "id": "app-store/new",
            "store": "app-store",
            "file": "app-store/new--ru.png",
            "sha256": hashlib.sha256(stamped).hexdigest(),
            "bytes": len(stamped),
            "width": 1280,
            "height": 800,
            "frame": new_key,
            "viewport": "desktop",
            "locale": "ru-RU",
            "channel": "app-store-iphone-ru",
            "proof": "stamped",
            "capturedAt": "2026-12-10T00:00:00Z",
            "commit": capture,
        },
    )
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
    _patch_contract(
        monkeypatch, "read_proof", lambda path: {"commit": capture, "screen": "new"}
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
    (root / "origa_ui").mkdir(exist_ok=True)
    (root / "origa_ui/src.rs").write_text("// ui\n", encoding="utf-8")
    _commit_all(root, "ui change")
    # The capture ran at the commit above; the proof lands on top of it.
    new = _write_proof(root, base, verdicts, scope="full", suffix=2)
    proof_path = root / new
    proof = ss.read_json(proof_path)
    capture_head = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    for verdict in proof["frames"].values():
        verdict["captureCommit"] = capture_head
    ss.write_json(proof_path, proof)
    _commit_all(root, "proof")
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
    _frame_path(root, key).write_bytes(_png(500, 900))
    _commit_all(root, "partial proof and a stray documentation image")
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
    stamped = _stamped(png, capture, "one")
    target = root / ss.STORE_DIR / "app-store/one--ru.png"
    target.write_bytes(stamped)
    image = _frame_path(root, key)
    image.parent.mkdir(parents=True, exist_ok=True)
    image.write_bytes(stamped)
    entry = _read_fragment(root, "app-store/one")
    entry.update(
        {
            "commit": capture,
            "sha256": hashlib.sha256(stamped).hexdigest(),
            "bytes": len(stamped),
            "width": 500,
            "height": 900,
        }
    )
    _write_fragment(root, "app-store/one", entry)
    relpath = _write_proof(
        root,
        base,
        {key: {"changed": True, "pixelDigest": hashlib.sha256(png).hexdigest()}},
        scope="partial",
    )
    assert contract.proof_issues(root, "HEAD", [relpath], []) == []

    image.write_bytes(_png(501, 900))
    assert any(
        "tracked image" in issue
        for issue in contract.proof_issues(root, "HEAD", [relpath], [])
    )
    image.write_bytes(stamped)
    _write_frame(root, key, png, "e" * 40, "one")
    assert any(
        "documentation frame is not from" in issue
        for issue in contract.proof_issues(root, "HEAD", [relpath], [])
    )
    image.write_bytes(stamped)
    entry["commit"] = "e" * 40
    _write_fragment(root, "app-store/one", entry)
    assert any(
        "manifest entry" in issue
        for issue in contract.proof_issues(root, "HEAD", [relpath], [])
    )
    entry["commit"] = capture
    _write_fragment(root, "app-store/one", entry)
    target.write_bytes(_png(502, 900))
    assert any(
        "pixelDigest" in issue
        for issue in contract.proof_issues(root, "HEAD", [relpath], [])
    )
    target.write_bytes(stamped)
    assert contract.proof_issues(root, "HEAD", [relpath], []) == []


def test_proof_reader_normalizes_schema1_and_accepts_schema2(
    tmp_path: Path,
) -> None:
    from _store_screenshots_proof import read_proof_file

    key = "one--one--mobile--ru-RU"
    legacy = tmp_path / "legacy.json"
    ss.write_json(
        legacy,
        {
            "schema": 1,
            "scope": "full",
            "captureCommit": "c" * 40,
            "baseCommit": "b" * 40,
            "capturedAt": "2026-12-10T00:00:00Z",
            "frames": {key: {"changed": True, "pixelDigest": "d" * 64}},
        },
    )
    normalized = read_proof_file(legacy)
    assert normalized is not None and normalized["schema"] == 2
    verdict = normalized["frames"][key]
    assert verdict["captureCommit"] == "c" * 40
    assert verdict["baseCommit"] == "b" * 40
    assert verdict["basePixelDigest"] is None

    modern = tmp_path / "modern.json"
    ss.write_json(
        modern,
        {
            "schema": 2,
            "scope": "partial",
            "capturedAt": "2026-12-11T00:00:00Z",
            "frames": {
                key: {
                    "changed": False,
                    "pixelDigest": "d" * 64,
                    "basePixelDigest": "e" * 64,
                    "captureCommit": "c" * 40,
                    "baseCommit": "b" * 40,
                    "capturedAt": "2026-12-11T00:00:00Z",
                }
            },
        },
    )
    read_back = read_proof_file(modern)
    assert read_back is not None
    assert read_back["frames"][key]["basePixelDigest"] == "e" * 64


def test_a_restamp_on_master_does_not_kill_a_changed_verdict(
    tmp_path: Path,
) -> None:
    """Per-frame pin (task #2834): master restamping a frame (same pixels,
    new stamp) must not read as 'base moved'; a pixel change must."""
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
    stamped = _stamped(png, capture, "one")
    target = root / ss.STORE_DIR / "app-store/one--ru.png"
    target.write_bytes(stamped)
    _frame_path(root, key).write_bytes(stamped)
    entry = _read_fragment(root, "app-store/one")
    entry.update(
        {
            "commit": capture,
            "sha256": hashlib.sha256(stamped).hexdigest(),
            "bytes": len(stamped),
            "width": 500,
            "height": 900,
        }
    )
    _write_fragment(root, "app-store/one", entry)
    relpath = _write_proof(
        root,
        base,
        {key: {"changed": True, "pixelDigest": hashlib.sha256(png).hexdigest()}},
        scope="partial",
    )
    assert contract.proof_issues(root, "HEAD", [relpath], []) == []
    _commit_all(root, "capture")

    git = lambda *args: subprocess.run(  # noqa: E731
        ["git", "-C", str(root), *args], check=True, capture_output=True
    )
    # Master restamps the OLD pixels under a new commit stamp: bytes move,
    # pixels do not, and the per-frame verdict must survive.
    git("checkout", "-q", "-b", "restamped", base)
    _write_frame(root, key, _png(390, 844), "e" * 40, "one")
    assert ss.prepare(root, None) == 0
    _commit_all(root, "master restamp")
    git("checkout", "-q", "master")
    issues = contract.proof_issues(root, "restamped", [relpath], [])
    assert not any("base moved" in issue for issue in issues)

    # Master actually moves the pixels: the verdict is left behind.
    git("checkout", "-q", "-b", "pixelmoved", base)
    _write_frame(root, key, _png(501, 900), "e" * 40, "one")
    assert ss.prepare(root, None) == 0
    _commit_all(root, "master pixel move")
    git("checkout", "-q", "master")
    issues = contract.proof_issues(root, "pixelmoved", [relpath], [])
    assert any("base moved for changed frame" in issue for issue in issues)


def test_schema2_file_base_digest_drives_the_gate(tmp_path: Path) -> None:
    """The file-carried `basePixelDigest` is load-bearing (review pin):
    ignoring it in `_verdict_base_digest` would leave this green."""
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
    stamped = _stamped(png, capture, "one")
    target = root / ss.STORE_DIR / "app-store/one--ru.png"
    target.write_bytes(stamped)
    image = _frame_path(root, key)
    image.parent.mkdir(parents=True, exist_ok=True)
    image.write_bytes(stamped)
    entry = _read_fragment(root, "app-store/one")
    entry.update(
        {
            "commit": capture,
            "sha256": hashlib.sha256(stamped).hexdigest(),
            "bytes": len(stamped),
            "width": 500,
            "height": 900,
        }
    )
    _write_fragment(root, "app-store/one", entry)
    relpath = _write_proof(
        root,
        base,
        {key: {"changed": True, "pixelDigest": hashlib.sha256(png).hexdigest()}},
        scope="partial",
    )
    assert contract.proof_issues(root, "HEAD", [relpath], []) == []
    proof = ss.read_json(root / relpath)
    proof["frames"][key]["basePixelDigest"] = "e" * 64
    ss.write_json(root / relpath, proof)
    assert any(
        "base moved for changed frame" in issue
        for issue in contract.proof_issues(root, "HEAD", [relpath], [])
    )


def _slotless_proof_tree(tmp_path: Path) -> tuple[Path, str, str, str]:
    root = _git_root(tmp_path)
    _extra_frame(root)
    base = _commit_all(root, "add slotless frame")
    key = "extra--extra--desktop--ru-RU"
    verdicts = {
        frame: {"changed": False, "pixelDigest": "d" * 64}
        for frame in ("one--one--mobile--ru-RU", "two--two--mobile--ru-RU")
    }
    verdicts[key] = {
        "changed": False,
        "pixelDigest": hashlib.sha256(_png(1280, 800)).hexdigest(),
    }
    relpath = _write_proof(root, base, verdicts, scope="full")
    _commit_all(root, "proof")
    return root, base, relpath, key


def test_branch_restamp_of_an_unchanged_slotless_frame_is_red(
    tmp_path: Path,
) -> None:
    """US-17 pin: the byte tolerance is for a master restamp only — a
    branch restamping an unchanged frame (same pixels, new stamp) is a
    finding, exactly as the pre-API gate judged it."""
    root, base, relpath, key = _slotless_proof_tree(tmp_path)
    _write_frame(root, key, _png(1280, 800), "e" * 40, "extra")
    issues = contract.proof_issues(root, base, [relpath], [])
    assert any(f"frame {key}" in issue and "differs from" in issue for issue in issues)

    # The same restamp performed by master (branch keeps the old bytes)
    # is tolerated: pixels never left the verdict behind.
    _write_frame(root, key, _png(1280, 800), "a" * 40, "extra")
    git = lambda *args: subprocess.run(  # noqa: E731
        ["git", "-C", str(root), *args], check=True, capture_output=True
    )
    git("checkout", "-q", "-b", "restamped", base)
    _write_frame(root, key, _png(1280, 800), "e" * 40, "extra")
    _commit_all(root, "master restamp")
    git("checkout", "-q", "master")
    issues = contract.proof_issues(root, "restamped", [relpath], [])
    assert not any(f"frame {key}" in issue for issue in issues)


def test_a_touched_schema1_proof_is_red(tmp_path: Path) -> None:
    """Transition pin: a schema 1 proof may anchor only while untouched;
    a PR that changes its proof file must bring schema 2."""
    root = _git_root(tmp_path)
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    key = "one--one--mobile--ru-RU"
    relpath = "docs/store-screenshots/proofs/issue-2182.json"
    ss.write_json(
        root / relpath,
        {
            "schema": 1,
            "scope": "partial",
            "captureCommit": "c" * 40,
            "baseCommit": base,
            "capturedAt": "2026-12-09T00:00:00Z",
            "frames": {key: {"changed": False, "pixelDigest": "d" * 64}},
        },
    )
    _commit_all(root, "legacy proof")
    issues = contract.proof_issues(root, base, [relpath], [])
    assert any("schema 1" in issue for issue in issues)
    # Against a base that already carries the file, it is an anchor again.
    issues = contract.proof_issues(root, "HEAD", [relpath], [])
    assert not any("schema 1" in issue for issue in issues)
    # The main transition case: the schema 1 proof already sits in the
    # base and the branch modifies it — still red, not only for new files.
    carried_base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    proof = ss.read_json(root / relpath)
    proof["frames"][key]["pixelDigest"] = "f" * 64
    ss.write_json(root / relpath, proof)
    _commit_all(root, "modify legacy proof")
    issues = contract.proof_issues(root, carried_base, [relpath], [])
    assert any("schema 1" in issue for issue in issues)


def test_one_verdict_captured_at_its_base_is_red(tmp_path: Path) -> None:
    """Per-frame scope pin: a single verdict with captureCommit equal to
    its baseCommit is a finding even inside a mixed proof."""
    root = _git_root(tmp_path)
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    key = "one--one--mobile--ru-RU"
    other_key = "two--two--mobile--ru-RU"
    relpath = _write_proof(
        root,
        base,
        {
            key: {"changed": False, "pixelDigest": "d" * 64},
            other_key: {"changed": False, "pixelDigest": "d" * 64},
        },
    )
    proof = ss.read_json(root / relpath)
    proof["frames"][key]["captureCommit"] = base
    ss.write_json(root / relpath, proof)
    _commit_all(root, "proof")
    issues = contract.proof_issues(root, "HEAD", [relpath], [])
    assert any("no new capture" in issue for issue in issues)


def test_slot_anchor_orders_by_frame_verdicts(tmp_path: Path) -> None:
    """Anchor pin: ordering reads the per-frame verdict fields, not any
    top-level proof fields (a normalized proof has none)."""
    root, _ = _repro_root(tmp_path)
    head = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    _write_files(root, {"docs/note.txt": "x\n"})
    other = _commit_all(root, "note")
    frame = "one--one--mobile--ru-RU"

    def verdict(captured_at: str, commit: str) -> dict:
        return {
            "changed": False,
            "pixelDigest": "d" * 64,
            "basePixelDigest": "e" * 64,
            "captureCommit": commit,
            "baseCommit": commit,
            "capturedAt": captured_at,
        }

    proofs = [
        (
            "docs/store-screenshots/proofs/a.json",
            {"frames": {frame: verdict("2026-12-13T00:00:00Z", other)}},
        ),
        (
            "docs/store-screenshots/proofs/b.json",
            {"frames": {frame: verdict("2026-12-14T00:00:00Z", head)}},
        ),
    ]
    assert contract.slot_anchor(root, frame, "", proofs) == head


def test_master_pixel_move_of_an_unchanged_slot_is_base_moved(
    tmp_path: Path,
) -> None:
    """Tolerance pin: the `not pixels_moved` guard is load-bearing — when
    master changed the pixels of an unchanged slot, a differing branch
    carrier reads 'base moved', never the restamp tolerance."""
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
        {
            key: {
                "changed": False,
                "pixelDigest": hashlib.sha256(_png(390, 844)).hexdigest(),
            }
        },
        scope="partial",
    )
    _commit_all(root, "proof")
    git = lambda *args: subprocess.run(  # noqa: E731
        ["git", "-C", str(root), *args], check=True, capture_output=True
    )
    git("checkout", "-q", "-b", "pixelmoved", base)
    _write_frame(root, key, _png(500, 900), "e" * 40, "one")
    assert ss.prepare(root, None) == 0
    _commit_all(root, "master pixel move")
    git("checkout", "-q", "master")
    # Branch carrier: old pixels under a new stamp (differs from the base
    # bytes, pixel-equal to the verdict).
    _write_frame(root, key, _png(390, 844), "e" * 40, "one")
    (root / ss.STORE_DIR / "app-store/one--ru.png").write_bytes(
        _frame_path(root, key).read_bytes()
    )
    issues = contract.proof_issues(root, "pixelmoved", [relpath], [])
    assert any(f"base moved for frame {key}" in issue for issue in issues)


def test_branch_restamp_of_an_unchanged_slot_is_red(tmp_path: Path) -> None:
    """Slot mirror of the slotless pin (review round 3): the
    `_master_restamped` condition at the `_unchanged_slot_issues` call
    site is load-bearing — replacing it with True lets a branch restamp
    of an unchanged slot pass the gate silently."""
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
        {
            key: {
                "changed": False,
                "pixelDigest": hashlib.sha256(_png(390, 844)).hexdigest(),
            }
        },
        scope="partial",
    )
    _commit_all(root, "proof")
    # Branch restamps both carriers of the unchanged slot: same pixels,
    # new stamp; master never touched the frame.
    _write_frame(root, key, _png(390, 844), "e" * 40, "one")
    (root / ss.STORE_DIR / "app-store/one--ru.png").write_bytes(
        _frame_path(root, key).read_bytes()
    )
    issues = contract.proof_issues(root, "HEAD", [relpath], [])
    assert any("app-store/one" in issue and "differs from" in issue for issue in issues)


def test_prepare_tracked_changed_frame_takes_captured_at_from_verdict(
    tmp_path: Path,
) -> None:
    """capturedAt pin: a changed frame taken from the tracked doc PNG
    (no run) records the verdict's capture time, not the base entry's."""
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
    stamped = _stamped(png, capture, "one")
    (root / ss.STORE_DIR / "app-store/one--ru.png").write_bytes(stamped)
    _frame_path(root, key).write_bytes(stamped)
    relpath = _write_proof(
        root,
        base,
        {key: {"changed": True, "pixelDigest": hashlib.sha256(png).hexdigest()}},
        scope="partial",
    )
    assert ss.prepare_with_proof(root, [], relpath, "HEAD") == 0
    assert _read_fragment(root, "app-store/one")["capturedAt"] == (
        "2026-12-09T00:00:00Z"
    )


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
    _write_frame(root, key, _png(1280, 800), "a" * 40, "extra")
    return {"commit": "a" * 40, "screen": "extra"}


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
    _frame_path(root, key).write_bytes(_png(500, 900))
    _commit_all(root, "rewrite slotless image")
    issues = ss.check(root, base)
    assert any(f"frame {key}" in issue and "differs" in issue for issue in issues)


def test_check_catches_a_slotless_frame_change(tmp_path: Path) -> None:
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


def test_a_changed_documentation_frame_of_an_unchanged_slot_is_red(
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
    _write_frame(root, key, _png(390, 900), "a" * 40, "one")
    issues = contract.proof_issues(root, "HEAD", [relpath], [])
    assert any("screenshots/" in issue and "differs" in issue for issue in issues)


def test_an_unknown_proof_base_commit_is_a_named_error(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    relpath = _write_proof(
        root,
        "b" * 40,
        {"one--one--mobile--ru-RU": {"changed": False, "pixelDigest": "d" * 64}},
    )
    with pytest.raises(ValueError, match="not in this checkout"):
        contract.proof_issues(root, "HEAD", [relpath], [])


def test_deleting_documentation_files_is_loud(tmp_path: Path) -> None:
    # No inventory in the fixture tree: the features deletion fails
    # closed (treated as claimed) and the store deletion is absolute.
    root = _git_root(tmp_path)
    issues = contract.proof_issues(
        root,
        "HEAD",
        [],
        [
            "end2end/documentation/features/one/screenshots/one--one--mobile--ru-RU.png",
            "docs/store-screenshots/app-store/one--ru.png",
        ],
    )
    assert len([i for i in issues if "deletion" in i]) == 2


def _write_inventory(root: Path, states_toml: str) -> None:
    path = root / contract.INVENTORY_RELPATH
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(states_toml, encoding="utf-8")


def _state_toml(
    scenario: str, screens: str, extra: str = "", status: str = "covered"
) -> str:
    return (
        "[[states]]\n"
        f'id = "variation:{scenario}"\n'
        'kind = "variation"\n'
        'route = "/home"\n'
        'source = "test-marker"\n'
        f'scenario = "{scenario}"\n'
        f"screens = [{screens}]\n"
        'viewports = ["mobile"]\n'
        f'status = "{status}"\n'
        'feature = "one"\n'
        f"{extra}"
    )


def _deletion_issues_for(root: Path, deleted: list[str]) -> list[str]:
    issues = contract.proof_issues(root, "HEAD", [], deleted)
    return [i for i in issues if "deletion" in i]


def test_deleting_a_claimed_documentation_frame_is_loud(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    _write_inventory(root, _state_toml("one", '"claimed"'))
    issues = _deletion_issues_for(
        root,
        [
            "end2end/documentation/features/one/screenshots/one--claimed--mobile--ru-RU.png"
        ],
    )
    assert len(issues) == 1 and "one--claimed" in issues[0]


def test_deleting_an_unclaimed_documentation_frame_is_allowed(
    tmp_path: Path,
) -> None:
    root = _git_root(tmp_path)
    _write_inventory(root, _state_toml("one", '"claimed"'))
    issues = _deletion_issues_for(
        root,
        [
            "end2end/documentation/features/one/screenshots/ghost--ghost--mobile--ru-RU.png"
        ],
    )
    assert issues == []


def test_an_alias_state_does_not_claim_a_documentation_frame(
    tmp_path: Path,
) -> None:
    # Parity with owningStatesForFrame: an aliasOf state never claims.
    root = _git_root(tmp_path)
    _write_inventory(root, _state_toml("one", '"alias-screen*"', 'aliasOf = "/home"\n'))
    issues = _deletion_issues_for(
        root,
        [
            "end2end/documentation/features/one/screenshots/"
            "one--alias-screen--mobile--ru-RU.png"
        ],
    )
    assert issues == []


def test_deleting_a_store_slot_frame_from_features_is_loud(
    tmp_path: Path,
) -> None:
    root = _git_root(tmp_path)
    _write_inventory(root, _state_toml("other", '"claimed"'))
    issues = _deletion_issues_for(
        root,
        ["end2end/documentation/features/one/screenshots/one--one--mobile--ru-RU.png"],
    )
    assert len(issues) == 1 and "one--one--mobile" in issues[0]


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
    entry = _read_fragment(root, "app-store/one")
    entry["capturedAt"] = "2026-12-11T00:00:00Z"
    _write_fragment(root, "app-store/one", entry)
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


def test_check_catches_a_rewritten_slotless_frame_entry(tmp_path: Path) -> None:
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
    _write_frame(root, key, _png(1280, 900), "a" * 40, "extra")
    _commit_all(root, "rewrite slotless documentation frame")
    issues = ss.check(root, base)
    assert any(
        f"frame {key}" in issue and "screenshots/" in issue and "differs" in issue
        for issue in issues
    )


def test_a_slotless_changed_frame_digest_is_checked(tmp_path: Path) -> None:
    root = _git_root(tmp_path)
    _extra_frame(root)
    base = _commit_all(root, "add slotless frame")
    key = "extra--extra--desktop--ru-RU"
    capture = "c" * 40
    _write_frame(root, key, _png(1280, 800), capture, "extra")
    verdicts = {
        frame: {"changed": False, "pixelDigest": "d" * 64}
        for frame in ("one--one--mobile--ru-RU", "two--two--mobile--ru-RU")
    }
    verdicts[key] = {
        "changed": True,
        "pixelDigest": hashlib.sha256(_png(1280, 800)).hexdigest(),
    }
    relpath = _write_proof(root, base, verdicts, scope="full")
    _write_frame(root, key, _png(500, 900), capture, "extra")
    issues = contract.proof_issues(root, "HEAD", [relpath], [])
    assert any(f"frame {key}" in issue and "pixelDigest" in issue for issue in issues)
    assert not any("documentation frame is not from" in issue for issue in issues)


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


# --- Reproducibility gate (task #2306) --------------------------------------


def _write_files(root: Path, files: dict[str, str]) -> None:
    for relpath, text in files.items():
        path = root / relpath
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")


def _point_carrier_at(root: Path, commit: str) -> str:
    """Point documentation frames and manifest at a real commit."""
    frames = ("one--one--mobile--ru-RU", "two--two--mobile--ru-RU")
    for frame in frames:
        _write_frame(root, frame, _png(390, 844), commit, frame.split("--")[1])
    ss.prepare(root, None)
    return _commit_all(root, "point carrier")


def _repro_root(tmp_path: Path) -> tuple[Path, str]:
    """A git carrier plus a two-scenario harness, anchored at the harness."""
    root = _git_root(tmp_path)
    _write_files(
        root,
        {
            "end2end/shots/inventory.generated.ts": (
                'import type { PresetId } from "./presets/registry.ts";\n'
                "export const descriptors = {\n"
                '  "one": { "id": "one", "preset": "p-one" },\n'
                '  "two": { "id": "two", "preset": "p-two" },\n'
                "};\n"
            ),
            "end2end/scripts/shots.ts": (
                'import "../shots/session.ts";\nimport "../shots/scenarios/index.ts";\n'
            ),
            "end2end/shots/session.ts": 'import "./helper.ts";\n',
            "end2end/shots/helper.ts": (
                'import { OnboardingPage } from "../pages";\n'
                "export const helper = OnboardingPage;\n"
            ),
            "end2end/shots/scenarios/one.ts": (
                'import { descriptors } from "../inventory.generated.ts";\n'
                "export const oneScenario = descriptors.one;\n"
            ),
            "end2end/shots/scenarios/two.ts": "export const twoScenario = 2;\n",
            "end2end/shots/scenarios/index.ts": (
                'import "./one.ts";\nimport "./two.ts";\n'
            ),
            "end2end/shots/presets/p-one.ts": (
                'import "../../pages/one.page.ts";\nexport const pOne = 1;\n'
            ),
            "end2end/shots/presets/p-two.ts": "export const pTwo = 2;\n",
            "end2end/shots/presets/index.ts": "export const presets = {};\n",
            "end2end/shots/presets/registry.ts": (
                'export type PresetId = "p-one" | "p-two";\n'
            ),
            "end2end/pages/one.page.ts": "export const onePage = 1;\n",
            "end2end/pages/index.ts": (
                'export { OnboardingPage } from "./onboarding.page";\n'
                'export { HomePage } from "./home.page";\n'
            ),
            "end2end/pages/onboarding.page.ts": (
                'import { BasePage } from "./base.page";\n'
                "export const OnboardingPage = BasePage;\n"
            ),
            "end2end/pages/home.page.ts": "export const HomePage = 1;\n",
            "end2end/pages/base.page.ts": "export const BasePage = 0;\n",
        },
    )
    harness = _commit_all(root, "harness")
    return root, _point_carrier_at(root, harness)


def _write_repro_proof(
    root: Path, capture: str, captured_at: str, name: str = "issue-2306"
) -> str:
    relpath = f"docs/store-screenshots/proofs/{name}.json"
    frames = {
        frame: {"changed": False, "pixelDigest": "d" * 64}
        for frame in ("one--one--mobile--ru-RU", "two--two--mobile--ru-RU")
    }
    ss.write_json(
        root / relpath,
        {
            "schema": 1,
            "scope": "full",
            "captureCommit": capture,
            "baseCommit": capture,
            "capturedAt": captured_at,
            "frames": frames,
        },
    )
    return relpath


def test_reproducibility_is_clean_on_a_fresh_carrier(tmp_path: Path) -> None:
    root, _ = _repro_root(tmp_path)
    assert contract.reproducibility_issues(root) == []


def test_a_preset_change_after_the_anchor_is_red(tmp_path: Path) -> None:
    """The #2171 instance: preset changed, PR diff never touched the slot."""
    root, _ = _repro_root(tmp_path)
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    path = root / "end2end/shots/presets/p-one.ts"
    path.write_text(path.read_text(encoding="utf-8") + "// changed\n", encoding="utf-8")
    _commit_all(root, "preset change")
    issues = contract.reproducibility_issues(root)
    assert any("app-store/one" in issue and "p-one.ts" in issue for issue in issues)
    assert not any("app-store/two" in issue for issue in issues)
    assert any("not reproducible" in issue for issue in ss.check(root, base))


def test_a_helper_reached_only_through_session_is_an_input(tmp_path: Path) -> None:
    root, _ = _repro_root(tmp_path)
    path = root / "end2end/shots/helper.ts"
    path.write_text("export const helper = 2;\n", encoding="utf-8")
    _commit_all(root, "helper change")
    issues = contract.reproducibility_issues(root)
    assert any("app-store/one" in issue for issue in issues)
    assert any("app-store/two" in issue for issue in issues)


def test_resolve_candidates_cover_directory_imports() -> None:
    assert contract._resolve_candidates(
        "end2end/helpers/onboarding.ts", "../pages"
    ) == ["end2end/pages.ts", "end2end/pages/index.ts"]
    assert contract._resolve_candidates(
        "end2end/shots/scenarios/words.ts", "../inventory.generated.ts"
    ) == ["end2end/shots/inventory.generated.ts"]
    assert contract._resolve_candidates(
        "end2end/pages/home.page.ts", "./base.page"
    ) == ["end2end/pages/base.page.ts", "end2end/pages/base.page/index.ts"]
    assert contract._resolve_candidates("end2end/shots/x.ts", "@playwright/test") == []


def test_a_page_object_via_directory_import_is_an_input(tmp_path: Path) -> None:
    """Live shape: helper imports `../pages`; the barrel re-exports expand."""
    root, _ = _repro_root(tmp_path)
    path = root / "end2end/pages/onboarding.page.ts"
    path.write_text(
        'import { BasePage } from "./base.page";\n'
        "export const OnboardingPage = BasePage + 1;\n",
        encoding="utf-8",
    )
    _commit_all(root, "page object change")
    issues = contract.reproducibility_issues(root)
    assert any(
        "app-store/one" in issue and "onboarding.page.ts" in issue for issue in issues
    )
    assert any(
        "app-store/two" in issue and "onboarding.page.ts" in issue for issue in issues
    )


def test_live_closures_include_page_objects() -> None:
    """Live tree pin: directory imports reach page objects for six scenarios.

    onboarding-steps captures through the raw Page API: its scenario and
    preset import no page object, so its closure honestly has none.
    """
    root = ss.repo_root()
    cache: dict = {}
    text = contract._cached_text(root, "HEAD", contract.END2END_CATALOG, cache)
    for scenario in (
        "home",
        "words",
        "kanji",
        "grammar-page",
        "lesson-example",
        "sets",
    ):
        preset = contract.preset_id(text, scenario)
        closure = contract._import_closure(
            root, "HEAD", contract._slot_starts(scenario, preset), cache
        )
        assert "end2end/pages/onboarding.page.ts" in closure, scenario
    preset = contract.preset_id(text, "onboarding-steps")
    closure = contract._import_closure(
        root, "HEAD", contract._slot_starts("onboarding-steps", preset), cache
    )
    assert not any(path.startswith("end2end/pages/") for path in closure)


def test_a_neighbour_scenario_change_stays_out_of_the_closure(
    tmp_path: Path,
) -> None:
    root, _ = _repro_root(tmp_path)
    path = root / "end2end/shots/scenarios/two.ts"
    path.write_text("export const twoScenario = 3;\n", encoding="utf-8")
    _commit_all(root, "two change")
    issues = contract.reproducibility_issues(root)
    assert any("app-store/two" in issue for issue in issues)
    assert not any("app-store/one" in issue for issue in issues)


def test_a_barrel_change_is_an_input_for_every_slot(tmp_path: Path) -> None:
    root, _ = _repro_root(tmp_path)
    path = root / "end2end/shots/scenarios/index.ts"
    path.write_text(path.read_text(encoding="utf-8") + "// barrel\n", encoding="utf-8")
    _commit_all(root, "barrel change")
    issues = contract.reproducibility_issues(root)
    assert any("app-store/one" in issue for issue in issues)
    assert any("app-store/two" in issue for issue in issues)


def test_a_visual_core_change_is_red(tmp_path: Path) -> None:
    root, _ = _repro_root(tmp_path / "visual")
    _write_files(root, {"origa/src/lib.rs": "pub fn x() {}\n"})
    _commit_all(root, "core change")
    issues = contract.reproducibility_issues(root)
    assert any("app-store/one" in issue for issue in issues)


def test_a_nonvisual_core_change_is_clean(tmp_path: Path) -> None:
    root, _ = _repro_root(tmp_path / "nonvisual")
    _write_files(root, {"origa/tests/it.rs": "// test\n"})
    _commit_all(root, "core test change")
    assert contract.reproducibility_issues(root) == []


def test_is_visual_input_table() -> None:
    assert contract.is_visual_input("origa_ui/src/a.rs")
    assert contract.is_visual_input("origa/src/lib.rs")
    assert not contract.is_visual_input("origa/tests/it.rs")
    assert not contract.is_visual_input("origa/README.md")
    assert not contract.is_visual_input("origa/src/x_test.rs")
    assert not contract.is_visual_input("origa/src/use_cases/tests/mod.rs")
    assert not contract.is_visual_input("origa/src/use_cases/tests/sample.apkg")
    assert not contract.is_visual_input("origa/src/test_support.rs")
    assert not contract.is_visual_input("origa/src/test_support/tests.rs")
    assert contract.is_visual_input("origa/src/use_cases/mod.rs")
    assert not contract.is_visual_input("end2end/shots/scenarios/one.ts")
    assert not contract.is_visual_input("scripts/store_screenshots.py")


def test_a_proof_anchor_shifts_past_an_input_change(tmp_path: Path) -> None:
    root, _ = _repro_root(tmp_path)
    path = root / "end2end/shots/presets/p-one.ts"
    path.write_text(path.read_text(encoding="utf-8") + "// changed\n", encoding="utf-8")
    capture = _commit_all(root, "preset change")
    assert any(
        "app-store/one" in issue for issue in contract.reproducibility_issues(root)
    )
    _write_repro_proof(root, capture, "2026-12-14T00:00:00Z")
    _commit_all(root, "proof")
    assert contract.reproducibility_issues(root) == []


def test_an_unreachable_anchor_with_same_inputs_is_clean(tmp_path: Path) -> None:
    """NFT-2: ancestry is not the anchor; identical inputs are."""
    root, anchor_head = _repro_root(tmp_path)
    git = lambda *args: subprocess.run(  # noqa: E731
        ["git", "-C", str(root), *args], check=True, capture_output=True
    )
    git("checkout", "-q", "-b", "side", anchor_head)
    _write_files(root, {"docs/side.txt": "side\n"})
    side = _commit_all(root, "side")
    git("checkout", "-q", "master")
    assert (
        subprocess.run(
            ["git", "-C", str(root), "merge-base", "--is-ancestor", side, "HEAD"]
        ).returncode
        != 0
    )
    _write_repro_proof(root, side, "2026-12-14T00:00:00Z")
    _commit_all(root, "proof")
    assert contract.reproducibility_issues(root) == []


def test_an_absent_proof_anchor_falls_back_to_the_manifest(tmp_path: Path) -> None:
    root, _ = _repro_root(tmp_path)
    _write_repro_proof(root, "e" * 40, "2026-12-14T00:00:00Z")
    _commit_all(root, "squash-merged proof")
    assert contract.reproducibility_issues(root) == []


def test_all_anchors_absent_is_a_loud_finding(tmp_path: Path) -> None:
    root, _ = _repro_root(tmp_path)
    _point_carrier_at(root, "e" * 40)
    issues = contract.reproducibility_issues(root)
    assert any("no anchor commit" in issue for issue in issues)


def test_slot_anchor_orders_proofs_totally_and_falls_back(tmp_path: Path) -> None:
    root, _ = _repro_root(tmp_path)
    head = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    frame = "one--one--mobile--ru-RU"

    def proof(captured_at: str, commit: str) -> dict:
        return {
            "capturedAt": captured_at,
            "captureCommit": commit,
            "frames": {frame: {}},
        }

    proofs = [
        (
            "docs/store-screenshots/proofs/a.json",
            proof("2026-12-13T00:00:00Z", "e" * 40),
        ),
        ("docs/store-screenshots/proofs/b.json", proof("2026-12-14T00:00:00Z", head)),
    ]
    assert contract.slot_anchor(root, frame, "f" * 40, proofs) == head
    # Latest proof absent: the manifest fallback wins when present.
    assert contract.slot_anchor(root, frame, head, proofs[:1]) == head
    # Nothing present at all: no anchor.
    assert contract.slot_anchor(root, frame, "f" * 40, proofs[:1]) is None
    # Equal capturedAt: captureCommit descending decides.
    other = "d" * 40
    _write_files(root, {"docs/note.txt": "x\n"})
    other = _commit_all(root, "note")
    tied = [
        ("docs/store-screenshots/proofs/a.json", proof("2026-12-14T00:00:00Z", head)),
        ("docs/store-screenshots/proofs/b.json", proof("2026-12-14T00:00:00Z", other)),
    ]
    assert contract.slot_anchor(root, frame, "", tied) == max(head, other)


def test_preset_id_parses_blocks_with_nested_braces() -> None:
    text = (
        "export const descriptors = {\n"
        '  one: {\n    id: "one",\n    preset: "p-one",\n'
        '    lessonSeed: { seed: 1, note: "a } brace" },\n  },\n'
        '  "two": {\n    id: "two",\n    preset: "p-two",\n  },\n'
        "};\n"
    )
    assert contract.preset_id(text, "one") == "p-one"
    assert contract.preset_id(text, "two") == "p-two"
    assert contract.preset_id(text, "missing") is None
    assert contract.preset_id(None, "one") is None


def test_a_head_side_preset_change_is_red(tmp_path: Path) -> None:
    """The descriptor is read on HEAD too: a new preset is an input."""
    root, _ = _repro_root(tmp_path)
    catalog = root / "end2end/shots/inventory.generated.ts"
    catalog.write_text(
        catalog.read_text(encoding="utf-8").replace('"p-one"', '"p-two"'),
        encoding="utf-8",
    )
    _commit_all(root, "descriptor preset swap")
    preset = root / "end2end/shots/presets/p-two.ts"
    preset.write_text("export const pTwo = 3;\n", encoding="utf-8")
    _commit_all(root, "new preset change")
    issues = contract.reproducibility_issues(root)
    assert any("app-store/one" in issue for issue in issues)


def test_removing_the_preset_from_inputs_turns_the_fixture_green(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Mutation pin: the red above is caused by the preset path itself."""
    root, _ = _repro_root(tmp_path)
    path = root / "end2end/shots/presets/p-one.ts"
    path.write_text(path.read_text(encoding="utf-8") + "// changed\n", encoding="utf-8")
    _commit_all(root, "preset change")
    assert any(
        "app-store/one" in issue for issue in contract.reproducibility_issues(root)
    )
    _patch_contract(
        monkeypatch, "preset_relpath", lambda preset: "end2end/shots/presets/absent.ts"
    )
    assert not any(
        "app-store/one" in issue for issue in contract.reproducibility_issues(root)
    )


def test_a_renamed_capture_input_counts_both_names_and_is_red(
    tmp_path: Path,
) -> None:
    """A rename is a change on both sides: the old anchor-side path and the
    new HEAD-side path are both capture inputs, so the slot is not
    reproducible from the anchor tree."""
    root, anchor = _repro_root(tmp_path)
    subprocess.run(
        [
            "git",
            "-C",
            str(root),
            "mv",
            "end2end/pages/home.page.ts",
            "end2end/pages/home-renamed.page.ts",
        ],
        check=True,
        capture_output=True,
    )
    index = root / "end2end/pages/index.ts"
    index.write_text(
        index.read_text(encoding="utf-8").replace(
            '"./home.page"', '"./home-renamed.page"'
        ),
        encoding="utf-8",
    )
    _commit_all(root, "rename home page object")

    from _store_screenshots_git import diff_paths_between

    paths = diff_paths_between(root, anchor)
    assert "end2end/pages/home.page.ts" in paths
    assert "end2end/pages/home-renamed.page.ts" in paths

    issues = contract.reproducibility_issues(root)
    assert any("app-store/one" in issue and "home" in issue for issue in issues)
    assert any("app-store/two" in issue and "home" in issue for issue in issues)


def test_a_deleted_capture_input_is_red_only_for_its_slot(tmp_path: Path) -> None:
    """Deleting a page object the preset imports breaks reproducibility for
    that scenario's slots even though the path vanishes from the HEAD
    closure: the anchor-side closure still names it."""
    root, _ = _repro_root(tmp_path)
    (root / "end2end/pages/one.page.ts").unlink()
    _commit_all(root, "delete one page object")
    issues = contract.reproducibility_issues(root)
    assert any("app-store/one" in issue and "one.page.ts" in issue for issue in issues)
    assert not any("app-store/two" in issue for issue in issues)


def test_nonvisual_ui_prefixes_are_not_visual_inputs() -> None:
    """The NON_VISUAL prefixes under origa_ui stay out of the visual set,
    while build inputs that bake pixels in (build.rs) stay in."""
    for path in (
        "origa_ui/tests/x.rs",
        "origa_ui/test-fixtures/x.json",
        "origa_ui/AGENTS.md",
        "origa_ui/Dockerfile",
        "origa_ui/.gitignore",
        "origa_ui/.dockerignore",
        "origa_ui/crontab",
        "origa_ui/.stylelintrc.json",
        "origa_ui/build_config.rs",
    ):
        assert not contract.is_visual_input(path), path
    assert contract.is_visual_input("origa_ui/build.rs")
    assert contract.is_visual_input("origa_ui/public/logo.svg")


def test_same_as_base_reads_the_legacy_images_path(tmp_path: Path) -> None:
    """A pure move (uwuwu#1844): the base predates documentation/features."""
    root = tmp_path / "repo"
    root.mkdir()
    git = lambda *args: subprocess.run(  # noqa: E731
        ["git", "-C", str(root), *args], check=True, capture_output=True
    )
    git("init", "-q", "-b", "master")
    git("config", "user.name", "Legacy Test")
    git("config", "user.email", "legacy@test.local")
    key = "one--one--mobile--ru-RU"
    legacy = root / "docs/ui-screenshots/images" / f"{key}.png"
    legacy.parent.mkdir(parents=True)
    legacy.write_bytes(_png(390, 844))
    git("add", "docs")
    git("commit", "-q", "-m", "legacy base")
    base = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    moved = root / "end2end/documentation/features/one/screenshots" / f"{key}.png"
    moved.parent.mkdir(parents=True)
    moved.write_bytes(_png(390, 844))
    relpath = f"end2end/documentation/features/one/screenshots/{key}.png"
    assert contract._same_as_base(root, base, relpath, moved)
    moved.write_bytes(_png(390, 900))
    assert not contract._same_as_base(root, base, relpath, moved)


def test_fragment_extra_field_is_a_loud_validation_error(tmp_path: Path) -> None:
    """Strict fragment schema (task #2834): a drifted field set is loud."""
    root, slot, _ = _fixture(tmp_path)
    entry = _read_fragment(root, slot["id"])
    entry["extra"] = "x"
    _write_fragment(root, slot["id"], entry)
    assert any(
        "manifest fragment fields drifted" in issue for issue in ss.validate(root)
    )


def test_legacy_manifest_in_the_tree_is_a_validation_error(tmp_path: Path) -> None:
    """Per-slot fragments replace the single manifest; its presence is stale."""
    root, _, _ = _fixture(tmp_path)
    ss.write_json(root / contract.MANIFEST_RELPATH, {"schema": 1, "entries": []})
    assert any("legacy manifest present" in issue for issue in ss.validate(root))


def _legacy_manifest_base(root: Path) -> tuple[str, dict[str, dict]]:
    """Rewrites the fragments of ``root`` as a pre-PR1 single manifest."""
    entries = ss.read_manifest_entries(root)
    for path in (root / contract.MANIFEST_DIR).glob("*/*.json"):
        path.unlink()
    ss.write_json(
        root / contract.MANIFEST_RELPATH,
        {
            "schema": 1,
            "generatedAt": "2026-12-01T00:00:00Z",
            "source": "repo-baseline",
            "label": "legacy",
            "entries": [entries[slot_id] for slot_id in sorted(entries)],
        },
    )
    return _commit_all(root, "legacy manifest base"), entries


def test_gate_accepts_the_migration_from_a_legacy_base_manifest(
    tmp_path: Path,
) -> None:
    """Transition window: base has the single manifest.json, the branch the
    per-slot fragments; per-slot gate compares equal entries and passes."""
    root = _git_root(tmp_path)
    legacy_base, entries = _legacy_manifest_base(root)
    assert ss.base_manifest_entries(root, legacy_base) == entries
    (root / contract.MANIFEST_RELPATH).unlink()
    for slot_id, entry in entries.items():
        _write_fragment(root, slot_id, entry)
    _commit_all(root, "fragments")
    assert ss.validate(root) == []
    assert ss.gate_issues(root, legacy_base) == []


def test_prepare_with_proof_reads_a_legacy_base_manifest(tmp_path: Path) -> None:
    """The dual base reader serves prepare --proof on a pre-PR1 base."""
    root = _git_root(tmp_path)
    legacy_base, entries = _legacy_manifest_base(root)
    relpath = "docs/store-screenshots/proofs/issue-2834.json"
    ss.write_json(
        root / relpath,
        {
            "schema": 2,
            "scope": "partial",
            "capturedAt": "2026-12-09T00:00:00Z",
            "frames": {},
        },
    )
    assert ss.prepare_with_proof(root, [], relpath, legacy_base) == 0
    assert not (root / contract.MANIFEST_RELPATH).exists()
    assert ss.read_manifest_entries(root) == entries
    assert ss.validate(root) == []


def test_schema2_proof_without_captured_at_is_invalid(tmp_path: Path) -> None:
    """Schema 2 requires the top-level `capturedAt`, as the TS reader does."""
    from _store_screenshots_proof import read_proof_file

    path = tmp_path / "proof.json"
    ss.write_json(
        path,
        {
            "schema": 2,
            "scope": "partial",
            "frames": {
                "one--one--mobile--ru-RU": {
                    "changed": False,
                    "pixelDigest": "d" * 64,
                    "basePixelDigest": "e" * 64,
                    "captureCommit": "c" * 40,
                    "baseCommit": "b" * 40,
                    "capturedAt": "2026-12-09T00:00:00Z",
                }
            },
        },
    )
    with pytest.raises(ValueError, match="invalid proof"):
        read_proof_file(path)


def _updated_slot_branch(
    root: Path,
    branch: str,
    slot_id: str,
    frame: str,
    screen: str,
    png: bytes,
    proof_suffix: int,
) -> None:
    """Branches off master, updates one slot through prepare_with_proof."""
    git = lambda *args: subprocess.run(  # noqa: E731
        ["git", "-C", str(root), *args], check=True, capture_output=True
    )
    base = git("rev-parse", "master").stdout.decode().strip()
    git("checkout", "-q", "-b", branch, "master")
    git("commit", "-q", "--allow-empty", "-m", f"anchor {branch}")
    anchor = git("rev-parse", "HEAD").stdout.decode().strip()
    _write_frame(root, frame, png, anchor, screen)
    relpath = _write_proof(
        root,
        base,
        {
            frame: {
                "changed": True,
                "pixelDigest": hashlib.sha256(png).hexdigest(),
                "captureCommit": anchor,
            }
        },
        scope="partial",
        suffix=proof_suffix,
    )
    assert ss.prepare_with_proof(root, [], relpath, "master") == 0
    assert _read_fragment(root, slot_id)["commit"] == anchor
    _commit_all(root, f"{branch} updates {slot_id}")
    assert ss.gate_issues(root, "master") == []
    assert ss.check(root, "master") == []


def test_updated_slot_is_green_and_two_branches_merge_cleanly(
    tmp_path: Path,
) -> None:
    """Green half of the per-slot gate (task #2834): a slot whose fragment
    and store frame move together passes gate_issues/check, and two branches
    updating different slots merge without a conflict and stay green."""
    root = _git_root(tmp_path)
    git = lambda *args: subprocess.run(  # noqa: E731
        ["git", "-C", str(root), *args], check=True, capture_output=True
    )
    _updated_slot_branch(
        root,
        "branch-a",
        "app-store/one",
        "one--one--mobile--ru-RU",
        "one",
        _png(500, 900),
        1,
    )
    _updated_slot_branch(
        root,
        "branch-b",
        "app-store/two",
        "two--two--mobile--ru-RU",
        "two",
        _png(501, 900),
        2,
    )
    git("checkout", "-q", "master")
    git("merge", "--no-ff", "--no-edit", "branch-a")
    git("checkout", "-q", "branch-b")
    git("merge", "--no-ff", "--no-edit", "master")
    assert git("status", "--porcelain").stdout.decode() == ""
    assert ss.gate_issues(root, "master") == []
    assert ss.check(root, "master") == []


def test_schema2_verdict_without_captured_at_is_invalid(tmp_path: Path) -> None:
    """Per-frame pin: a schema 2 verdict without its own `capturedAt`
    is invalid even when the top level carries one."""
    from _store_screenshots_proof import read_proof_file

    path = tmp_path / "proof.json"
    verdict = {
        "changed": False,
        "pixelDigest": "d" * 64,
        "basePixelDigest": "e" * 64,
        "captureCommit": "c" * 40,
        "baseCommit": "b" * 40,
    }
    ss.write_json(
        path,
        {
            "schema": 2,
            "scope": "partial",
            "capturedAt": "2026-12-09T00:00:00Z",
            "frames": {"one--one--mobile--ru-RU": verdict},
        },
    )
    with pytest.raises(ValueError, match="invalid proof frame"):
        read_proof_file(path)


FRAME_A = "a--a--mobile--ru-RU"
FRAME_B = "b--b--mobile--ru-RU"
FRAME_C = "c--c--mobile--ru-RU"


def _proof_payload(frames: list[str], captured_at: str, commit: str) -> dict:
    """A schema 2 proof: one changed verdict per frame, all from one commit."""
    return {
        "schema": 2,
        "scope": "partial",
        "capturedAt": captured_at,
        "frames": {
            frame: {
                "changed": True,
                "pixelDigest": "1" * 64,
                "basePixelDigest": "2" * 64,
                "captureCommit": commit,
                "baseCommit": "0" * 40,
                "capturedAt": captured_at,
            }
            for frame in frames
        },
    }


def _write_proofs(root: Path, payloads: dict[str, dict]) -> None:
    directory = root / contract.PROOFS_DIR
    directory.mkdir(parents=True, exist_ok=True)
    for name, payload in payloads.items():
        ss.write_json(directory / name, payload)


def _proof_names(root: Path) -> list[str]:
    directory = root / contract.PROOFS_DIR
    if not directory.is_dir():
        return []
    return sorted(path.name for path in directory.glob("*.json"))


def test_compaction_keeps_only_the_latest_verdict_per_frame(tmp_path: Path) -> None:
    """A file survives while at least one of its verdicts is a frame anchor."""
    from _store_screenshots_proof import redundant_proofs

    root = tmp_path
    old, new = "a" * 40, "b" * 40
    _write_proofs(
        root,
        {
            "issue-1.json": _proof_payload(
                [FRAME_A, FRAME_B], "2026-12-01T00:00:00Z", old
            ),
            # Supersedes FRAME_A only: issue-1 stays the anchor of FRAME_B.
            "issue-2.json": _proof_payload([FRAME_A], "2026-12-02T00:00:00Z", new),
            # Supersedes FRAME_B as well: issue-1 is now fully covered.
            "issue-3.json": _proof_payload([FRAME_B], "2026-12-03T00:00:00Z", new),
            # Older than issue-4 for its only frame.
            "issue-4.json": _proof_payload([FRAME_C], "2026-12-04T00:00:00Z", old),
            "issue-5.json": _proof_payload([FRAME_C], "2026-12-01T00:00:00Z", new),
        },
    )
    removed = [path.name for path in redundant_proofs(root)]
    assert removed == ["issue-1.json", "issue-5.json"]
    assert ss.compact_proofs(root) == 2
    assert _proof_names(root) == ["issue-2.json", "issue-3.json", "issue-4.json"]
    # Idempotent: a second pass finds nothing.
    assert redundant_proofs(root) == []
    assert ss.compact_proofs(root) == 0
    assert _proof_names(root) == ["issue-2.json", "issue-3.json", "issue-4.json"]


def test_compaction_ties_break_on_path_like_the_anchor(tmp_path: Path) -> None:
    """Equal capturedAt and commit: the greater path is the anchor."""
    from _store_screenshots_proof import redundant_proofs

    root = tmp_path
    commit = "c" * 40
    _write_proofs(
        root,
        {
            "issue-1.json": _proof_payload([FRAME_A], "2026-12-01T00:00:00Z", commit),
            "issue-2.json": _proof_payload([FRAME_A], "2026-12-01T00:00:00Z", commit),
        },
    )
    assert [path.name for path in redundant_proofs(root)] == ["issue-1.json"]


def test_compaction_is_idempotent_after_the_last_proof(tmp_path: Path) -> None:
    root = tmp_path
    _write_proofs(
        root,
        {"issue-9.json": _proof_payload([FRAME_A], "2026-12-01T00:00:00Z", "d" * 40)},
    )
    assert ss.compact_proofs(root) == 0
    assert _proof_names(root) == ["issue-9.json"]


def test_compaction_without_a_proofs_directory_is_a_no_op(tmp_path: Path) -> None:
    assert ss.compact_proofs(tmp_path) == 0
    assert not (tmp_path / contract.PROOFS_DIR).exists()


def test_compaction_reads_a_damaged_proof_loudly(tmp_path: Path) -> None:
    from _store_screenshots_proof import redundant_proofs

    root = tmp_path
    _write_proofs(
        root,
        {"issue-1.json": _proof_payload([FRAME_A], "2026-12-01T00:00:00Z", "e" * 40)},
    )
    (root / contract.PROOFS_DIR / "issue-2.json").write_text("[]", encoding="utf-8")
    with pytest.raises(ValueError, match="invalid proof"):
        redundant_proofs(root)


def test_prepare_compacts_superseded_proofs(tmp_path: Path) -> None:
    """The repo-baseline prepare path runs the compaction after the manifest."""
    root, _, _ = _fixture(tmp_path)
    _write_proofs(
        root,
        {
            "issue-1.json": _proof_payload([FRAME_A], "2026-12-01T00:00:00Z", "a" * 40),
            "issue-2.json": _proof_payload([FRAME_A], "2026-12-02T00:00:00Z", "b" * 40),
        },
    )
    assert ss.prepare(root, None) == 0
    assert _proof_names(root) == ["issue-2.json"]
