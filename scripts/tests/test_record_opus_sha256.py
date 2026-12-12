"""uwuwu#2035: the sha256 step must cover every manifest row."""

from __future__ import annotations

import hashlib
import importlib.util
import json
from pathlib import Path
from types import ModuleType

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]


@pytest.fixture(scope="module")
def module() -> ModuleType:
    spec = importlib.util.spec_from_file_location(
        "record_opus_sha256", REPO_ROOT / "tts" / "record_opus_sha256.py"
    )
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot load tts/record_opus_sha256.py")
    loaded = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(loaded)
    return loaded


def test_records_the_digest_of_each_opus(tmp_path: Path, module: ModuleType) -> None:
    # Arrange
    opus_dir = tmp_path / "opus"
    opus_dir.mkdir()
    (opus_dir / "key.opus").write_bytes(b"opus-bytes")
    manifest = tmp_path / "manifest.json"
    manifest.write_text(json.dumps([{"id": "key"}]), encoding="utf-8")
    # Act
    import sys

    argv = sys.argv
    sys.argv = [
        "record_opus_sha256",
        "--manifest",
        str(manifest),
        "--opus-dir",
        str(opus_dir),
    ]
    try:
        module.main()
    finally:
        sys.argv = argv
    # Assert
    assert (
        json.loads(manifest.read_text())[0]["sha256"]
        == hashlib.sha256(b"opus-bytes").hexdigest()
    )
