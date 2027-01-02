"""uwuwu#2035: the deploy step in tts/README.md must be runnable from a checkout."""

from __future__ import annotations

import importlib.util
import json
import sys
from pathlib import Path
from types import ModuleType

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
MODULE_PATH = REPO_ROOT / "tts" / "deploy_counter_audio.py"


@pytest.fixture(scope="module")
def deploy() -> ModuleType:
    sys.path.insert(0, str(MODULE_PATH.parent))
    spec = importlib.util.spec_from_file_location("deploy_counter_audio", MODULE_PATH)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {MODULE_PATH}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def _corpus(
    tmp_path: Path, rows: list[dict], data: bytes = b"opus"
) -> tuple[Path, Path]:
    manifest = tmp_path / "manifest.json"
    manifest.write_text(json.dumps(rows), encoding="utf-8")
    opus_dir = tmp_path / "opus"
    opus_dir.mkdir(exist_ok=True)
    for row in rows:
        (opus_dir / f"{row['id']}.opus").write_bytes(data)
    return manifest, opus_dir


def test_load_corpus_accepts_a_complete_manifest(
    deploy: ModuleType, tmp_path: Path
) -> None:
    rows = [{"id": "a"}, {"id": "b"}]
    manifest, opus_dir = _corpus(tmp_path, rows)
    assert deploy.load_corpus(manifest, opus_dir, 2) == {"a": b"opus", "b": b"opus"}


def test_load_corpus_rejects_a_partial_or_duplicate_manifest(
    deploy: ModuleType, tmp_path: Path
) -> None:
    manifest, opus_dir = _corpus(tmp_path, [{"id": "a"}, {"id": "a"}])
    with pytest.raises(SystemExit, match="unique keys"):
        deploy.load_corpus(manifest, opus_dir, 2)


def test_load_corpus_rejects_a_sha_mismatch(deploy: ModuleType, tmp_path: Path) -> None:
    import hashlib

    rows = [{"id": "a", "sha256": hashlib.sha256(b"other").hexdigest()}]
    manifest, opus_dir = _corpus(tmp_path, rows)
    with pytest.raises(SystemExit, match="sha256 mismatch"):
        deploy.load_corpus(manifest, opus_dir, 1)


def test_deploy_recipe_points_to_a_committed_script() -> None:
    readme = (REPO_ROOT / "tts" / "README.md").read_text(encoding="utf-8")
    assert "tts/deploy_counter_audio.py" in readme
    assert "deploy_v2.py" not in readme


def test_guard_prod_refuses_production_without_both_envs(
    deploy: ModuleType, monkeypatch
) -> None:
    monkeypatch.delenv("ORIGA_CDN_TARGET", raising=False)
    monkeypatch.delenv("ORIGA_CDN_PROD_OK", raising=False)
    with pytest.raises(SystemExit):
        deploy.guard_prod("origa-content")
    # Dev (the default) passes silently.
    deploy.guard_prod("dev-origa-content")


def test_guard_prod_allows_production_with_both_envs(
    deploy: ModuleType, monkeypatch
) -> None:
    monkeypatch.setenv("ORIGA_CDN_TARGET", "prod")
    monkeypatch.setenv("ORIGA_CDN_PROD_OK", "1")
    deploy.guard_prod("origa-content")  # warns on stderr, does not raise
