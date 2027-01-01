"""Part of _store_screenshots_contract_g.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
from typing import Final, Iterable

UI_ROOT: Final[str] = "origa_ui/"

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

def fragment_slot_id(relpath: str) -> str:
    """Slot id named by a fragment path (inverse of `fragment_relpath`)."""
    parts = relpath.replace("\\", "/").split("/")
    # [..., "manifest", "<store>", "<name>.json"]
    return f"{parts[-2]}/{parts[-1][: -len('.json')]}"
