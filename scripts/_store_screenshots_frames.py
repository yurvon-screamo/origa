"""Frame facts: where a frame lives, what it holds, whether a path can
alter its pixels.

read_shot derives sha256/size/commit/screen from the PNG bytes and its
proof stamp (the JSON registry is gone, uwuwu#1844). is_ui_change and
is_visual_input classify changed paths by whether they can change a
rendered screen — the inputs of the proof gate's scope rules.
"""

from __future__ import annotations

from pathlib import Path
from typing import Final

from _store_screenshots_deletion import FEATURES_RELPATH
from _store_screenshots_manifest import sha256_of
from _store_screenshots_png import png_size, read_proof

UI_ROOT: Final[str] = "origa_ui/"
# Non-visual inputs under the UI root. Everything else — public/ logos,
# fonts, build.rs, Cargo.toml, Trunk.toml — can change the pixels.
NON_VISUAL: Final[tuple[str, ...]] = (
    "origa_ui/tests/",
    "origa_ui/test-fixtures/",
    "origa_ui/AGENTS.md",
    "origa_ui/crontab",
    "origa_ui/Dockerfile",
    "origa_ui/.gitignore",
    "origa_ui/.dockerignore",
    "origa_ui/.stylelintrc.json",
    "origa_ui/build_config.rs",
)
EXPECTED_STORES: Final[tuple[str, ...]] = (
    "app-store",
    "google-play",
    "rustore",
    "microsoft-store",
)


def frame_image_path(root: Path, key: str) -> Path | None:
    """The documentation PNG of a frame key, wherever its feature folder is."""
    matches = sorted((root / FEATURES_RELPATH).glob(f"*/screenshots/{key}.png"))
    return matches[0] if matches else None


def frame_relpath(root: Path, key: str) -> str:
    """Repo-relative path of a frame PNG (fallback under misc when absent)."""
    found = frame_image_path(root, key)
    if found is not None:
        return found.relative_to(root).as_posix()
    return f"{FEATURES_RELPATH}/misc/screenshots/{key}.png"


def read_shot(root: Path, key: str) -> dict | None:
    """The shot facts of a documentation frame, derived from its PNG bytes.

    Replaces the demolished JSON registry (uwuwu#1844): sha256 and size from
    the bytes, commit/screen from the proof stamp when present.
    """
    image = frame_image_path(root, key)
    if image is None:
        return None
    width, height = png_size(image)
    proof = read_proof(image)
    parts = key.split("--")
    screen = proof["screen"] if proof else "--".join(parts[1:-2])
    return {
        "sha256": sha256_of(image),
        "width": width,
        "height": height,
        "commit": proof["commit"] if proof else "",
        "screen": screen,
        "capturedAt": "",
    }


def is_ui_change(path: str) -> bool:
    """Whether a changed path can alter a rendered screen."""
    name = path.replace("\\", "/")
    if not name.startswith(UI_ROOT):
        return False
    if any(name.startswith(prefix) for prefix in NON_VISUAL):
        return False
    if name.endswith(("_test.rs", "_tests.rs", ".md", ".sh", ".c")):
        return False
    return True


def is_visual_input(path: str) -> bool:
    """Whether a changed path can alter capture pixels (task #2306).

    `origa_ui/**` via `is_ui_change`, plus the `origa/**` core the UI links
    (`origa_ui/Cargo.toml`: `workspace = true`) outside the same
    non-visual classes: tests, docs and shell/C helpers.
    """
    if is_ui_change(path):
        return True
    name = path.replace("\\", "/")
    if not name.startswith("origa/"):
        return False
    if name.startswith("origa/tests/"):
        return False
    # Core test modules (`origa/src/**/tests/`, `test_support*`) compile
    # under `#[cfg(test)]` only and are absent from the wasm32 dep-info.
    if name.startswith("origa/src/test_support"):
        return False
    if name.startswith("origa/src/") and "/tests/" in name:
        return False
    if name.endswith(("_test.rs", "_tests.rs", ".md", ".sh", ".c")):
        return False
    return True
