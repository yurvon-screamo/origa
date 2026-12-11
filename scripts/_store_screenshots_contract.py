"""Contracts and validation for the store screenshot folder (task #1778).

This module owns the carrier facts: the slot catalog, the manifest, the
comparison against the shots registry and the ADR-068 media registry, and the
checks that bind a frame to the tree it was captured from. The CLI in
``store_screenshots.py`` uses it for preparation and validation.
"""

from __future__ import annotations

import hashlib
import json
import subprocess
from pathlib import Path
from typing import Final, Iterable

from _store_screenshots_git import git, git_show_bytes, git_show_json
from _store_screenshots_png import pixel_digest, png_size, read_proof
from _store_screenshots_proof import read_proof_file

SCHEMA: Final[int] = 1
STORE_DIR: Final[str] = "docs/store-screenshots"
CATALOG_RELPATH: Final[str] = f"{STORE_DIR}/catalog.json"
MANIFEST_RELPATH: Final[str] = f"{STORE_DIR}/manifest.json"
BASE_IMAGES_RELPATH: Final[str] = "docs/ui-screenshots/images"
SHOT_REGISTRY_RELPATH: Final[str] = "docs/ui-screenshots/shots"
SHOT_INDEX_RELPATH: Final[str] = "docs/ui-screenshots/README.md"
PROOFS_DIR: Final[str] = f"{STORE_DIR}/proofs"
STORE_README_RELPATH: Final[str] = f"{STORE_DIR}/README.md"
STORE_ASSETS_RELPATH: Final[str] = "docs/media/store-assets.json"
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


def read_json(path: Path) -> dict:
    """Read a JSON object; an unreadable contract is a loud failure."""
    return json.loads(path.read_text(encoding="utf-8"))


def write_json(path: Path, payload: dict) -> None:
    """Write a JSON object with a stable key order and a trailing newline."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )


def sha256_of(path: Path) -> str:
    """SHA256 of a file, streamed."""
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def load_catalog(root: Path) -> dict:
    """Read the slot catalog and refuse a foreign schema."""
    catalog = read_json(root / CATALOG_RELPATH)
    if catalog.get("schema") != SCHEMA:
        raise ValueError(
            f"catalog schema is {catalog.get('schema')!r}, this script speaks {SCHEMA!r}"
        )
    return catalog


def known_channels(root: Path) -> set[str]:
    """Channels the ADR-068 registry knows about."""
    registry = read_json(root / STORE_ASSETS_RELPATH)
    return {str(asset["channel"]) for asset in registry["assets"]}


def legacy_shas(root: Path) -> set[str]:
    """Hashes of published legacy assets — never reuse their pixels."""
    registry = read_json(root / STORE_ASSETS_RELPATH)
    return {str(asset["sha256"]) for asset in registry["assets"]}


def catalog_slots(root: Path, catalog: dict) -> tuple[list[str], dict[str, dict]]:
    """Check the catalog shape and index its slots."""
    issues: list[str] = []
    stores = {str(store["id"]) for store in catalog.get("stores", [])}
    if stores != set(EXPECTED_STORES):
        issues.append(f"catalog stores {sorted(stores)} != {list(EXPECTED_STORES)}")

    channels = known_channels(root)
    slots: dict[str, dict] = {}
    for slot in catalog.get("slots", []):
        slot_id = str(slot["id"])
        if slot_id in slots:
            issues.append(f"duplicate catalog slot {slot_id}")
        slots[slot_id] = slot
        if slot["store"] not in stores:
            issues.append(f"slot {slot_id}: unknown store {slot['store']}")
        if not slot["file"].startswith(f"{slot['store']}/"):
            issues.append(f"slot {slot_id}: file is outside its store folder")
        if slot["channel"] is not None and slot["channel"] not in channels:
            issues.append(f"slot {slot_id}: unknown registry channel {slot['channel']}")
    return issues, slots


def entry_issues(root: Path, slot_id: str, slot: dict, entry: dict) -> list[str]:
    """Check one manifest row against its catalog slot and shot registry."""
    issues: list[str] = []
    if entry.get("frame") != slot["frame"]:
        issues.append(f"slot {slot_id}: manifest frame drifted from the catalog")
    if entry.get("channel") != slot["channel"]:
        issues.append(f"slot {slot_id}: manifest channel drifted from the catalog")
    # Squash and rebase merges are enabled in this repository, so a capture
    # commit need not be reachable from HEAD. Freshness is proved by the PR
    # proof and its verdicts, not by ancestry.
    commit = str(entry.get("commit", ""))
    if len(commit) != 40 or any(char not in "0123456789abcdef" for char in commit):
        issues.append(f"slot {slot_id}: malformed capture commit")
    if not entry.get("capturedAt"):
        issues.append(f"slot {slot_id}: no capture time in the manifest")

    frame_key = str(slot["frame"])
    shot_path = root / SHOT_REGISTRY_RELPATH / f"{frame_key}.json"
    if not shot_path.is_file():
        return issues + [f"slot {slot_id}: no shot registry entry {frame_key}"]
    shot = read_json(shot_path)
    if commit != shot.get("commit"):
        issues.append(f"slot {slot_id}: capture commit differs from the shot registry")
    target = root / STORE_DIR / slot["file"]
    if not target.is_file():
        return issues + [f"slot {slot_id}: frame file is absent: {slot['file']}"]

    digest = sha256_of(target)
    if digest != entry["sha256"]:
        issues.append(f"slot {slot_id}: frame sha256 differs from the manifest")
    if entry.get("bytes") != target.stat().st_size:
        issues.append(f"slot {slot_id}: frame size in bytes differs from the file")
    if digest != shot["sha256"]:
        issues.append(f"slot {slot_id}: frame drifted from the shots registry")
    if png_size(target) != (shot["width"], shot["height"]):
        issues.append(f"slot {slot_id}: frame size differs from the shot")

    proof = read_proof(target)
    if proof is None:
        if entry.get("proof") != "registry-only":
            issues.append(f"slot {slot_id}: undecided proof status")
    elif entry.get("proof") != "stamped":
        issues.append(f"slot {slot_id}: proof stamp not declared in the manifest")
    elif proof["commit"] != commit or proof["screen"] != shot.get("screen"):
        issues.append(f"slot {slot_id}: proof stamp disagrees with the provenance")
    return issues


def manifest_issues(root: Path, manifest: dict, slots: dict[str, dict]) -> list[str]:
    """Check manifest rows, orphan entries and legacy reuse."""
    issues: list[str] = []
    entries = {str(entry["id"]): entry for entry in manifest.get("entries", [])}
    for slot_id, slot in slots.items():
        entry = entries.get(slot_id)
        if entry is None:
            issues.append(f"slot {slot_id}: no manifest entry")
            continue
        issues.extend(entry_issues(root, slot_id, slot, entry))
    for slot_id in entries.keys() - slots.keys():
        issues.append(f"manifest entry {slot_id} has no catalog slot")

    legacy = legacy_shas(root)
    for entry in manifest.get("entries", []):
        if entry.get("sha256") in legacy:
            issues.append(
                f"entry {entry['id']}: a legacy CDN asset was reused as a frame"
            )
    return issues


def render_index(entries: list[dict]) -> str:
    """The registry view, byte-for-byte as `renderIndex` writes it in TS."""
    ordered = sorted(
        entries,
        key=lambda entry: (
            str(entry.get("scenario", "")),
            str(entry.get("screen", "")),
            str(entry.get("viewport", "")),
            str(entry.get("locale", "")),
        ),
    )
    lines = [
        "# Свежие скрины приложения",
        "",
        "<!-- Сгенерировано: npm run shots -- index. Не редактировать вручную. -->",
        "",
        "Реестр захватов интерфейса: что снято, когда, из какого коммита и по какой ссылке.",
        "Источник данных — `docs/ui-screenshots/shots/*.json`.",
        "Базовые PNG для diffs в PR: `docs/ui-screenshots/images/` (в гейт-PR их пишет `capture --base`; `shots -- store` — разовый локальный прогон).",
        "",
        "| Экран | Сценарий | Вьюпорт | Локаль | Размер | Снято | Коммит | Ссылка |",
        "| --- | --- | --- | --- | --- | --- | --- | --- |",
    ]
    for entry in ordered:
        link = f"[png]({entry['url']})" if entry.get("url") else "не загружен"
        lines.append(
            "| {} | {} | {} | {} | {}×{} | {} | {} | {} |".format(
                entry.get("screen", ""),
                entry.get("scenario", ""),
                entry.get("viewport", ""),
                entry.get("locale", ""),
                entry.get("width", ""),
                entry.get("height", ""),
                entry.get("capturedAt", ""),
                str(entry.get("commit", ""))[:8],
                link,
            )
        )
    if not ordered:
        lines.append("| — | — | — | — | — | — | — | — |")
    lines.extend(
        [
            "",
            "## Как обновить",
            "",
            "```bash",
            "cd end2end && npm run shots -- capture --scenario home --label issue-000 --upload",
            "```",
            "",
            "С правкой интерфейса съёмка идёт с proof: `capture --scenario ... --base origin/master --proof docs/store-screenshots/proofs/issue-<задача>.json`. "
            "Реестр и эта таблица обновляются только для кадров, чьи пиксели изменились.",
        ]
    )
    return "\n".join(lines) + "\n"


def index_issues(root: Path) -> list[str]:
    """A registry-only PR must keep the generated index in sync (Python gate)."""
    directory = root / SHOT_REGISTRY_RELPATH
    entries = (
        [read_json(path) for path in sorted(directory.glob("*.json"))]
        if directory.is_dir()
        else []
    )
    expected = render_index(entries)
    index_path = root / SHOT_INDEX_RELPATH
    if not index_path.is_file():
        return [f"registry index is absent: {SHOT_INDEX_RELPATH}"]
    if index_path.read_text(encoding="utf-8") != expected:
        return ["registry index differs from renderIndex(registry entries)"]
    return []


def validate(root: Path) -> list[str]:
    """Check the carrier: catalog, files, manifest and shot registry agree."""
    issues, slots = catalog_slots(root, load_catalog(root))
    manifest_path = root / MANIFEST_RELPATH
    if not manifest_path.is_file():
        return issues + [f"manifest is absent: run prepare ({MANIFEST_RELPATH})"]
    manifest = read_json(manifest_path)
    if manifest.get("schema") != SCHEMA:
        issues.append(f"manifest schema is {manifest.get('schema')!r}")
    return issues + manifest_issues(root, manifest, slots) + index_issues(root)


def _diff_paths(
    root: Path, revision_range: str, diff_filter: str | None = None
) -> list[str]:
    """Paths of a git diff, optionally filtered by status."""
    command = ["diff", "--name-only"]
    if diff_filter:
        command.append(diff_filter)
    command.append(revision_range)
    return [line for line in git(root, *command).splitlines() if line]


def _frame_paths(key: str) -> set[str]:
    return {
        f"{BASE_IMAGES_RELPATH}/{key}.png",
        f"{SHOT_REGISTRY_RELPATH}/{key}.json",
    }


def _base_moved_paths(root: Path, proof: dict, base: str) -> set[str]:
    """Carrier paths changed between the proof base and the current base."""
    try:
        git(root, "cat-file", "-e", proof["baseCommit"] + "^{commit}")
    except subprocess.CalledProcessError as error:
        raise ValueError(
            f"proof baseCommit is not in this checkout: {proof['baseCommit']}"
        ) from error
    return set(_diff_paths(root, f"{proof['baseCommit']}..{base}"))


def _is_proof_path(path: str) -> bool:
    return path.startswith(f"{PROOFS_DIR}/") and path.endswith(".json")


def _is_carrier_path(path: str) -> bool:
    """A path that holds frame bytes or the manifest, not docs or proofs."""
    if path.startswith(f"{PROOFS_DIR}/") or path in (
        CATALOG_RELPATH,
        STORE_README_RELPATH,
    ):
        return False
    return path.startswith(f"{STORE_DIR}/") and (
        path.endswith(".png") or path == MANIFEST_RELPATH
    )


def _deletion_issues(removed: Iterable[str]) -> list[str]:
    return [
        f"deletion of {path} is not supported — restore the frame"
        for path in removed
        if not _is_proof_path(path)
        and path != STORE_README_RELPATH
        and path.startswith(
            (f"{STORE_DIR}/", f"{SHOT_REGISTRY_RELPATH}/", f"{BASE_IMAGES_RELPATH}/")
        )
    ]


def _scope_issues(proof: dict, ui_changed: bool, slots: list[dict]) -> list[str]:
    issues: list[str] = []
    if ui_changed and proof["scope"] != "full":
        issues.append("a UI change needs scope=full")
    if not ui_changed and proof["scope"] not in ("full", "partial"):
        issues.append("a store-only change needs scope=full or partial")
    if proof["captureCommit"] == proof["baseCommit"]:
        issues.append("proof captureCommit equals baseCommit — no new capture")
    if proof["scope"] == "full":
        for slot in slots:
            if str(slot["frame"]) not in proof["frames"]:
                issues.append(f"proof has no verdict for frame {slot['frame']}")
    return issues


def _changed_slot_issues(
    root: Path,
    slot: dict,
    proof: dict,
    current_entry: dict | None,
    moved: set[str],
) -> list[str]:
    key = str(slot["frame"])
    slot_id = str(slot["id"])
    frame_files = _frame_paths(key) | {f"{STORE_DIR}/{slot['file']}"}
    if moved & frame_files:
        return [
            f"base moved for changed frame {key}: merge the base into the branch, "
            "or recapture with --base"
        ]
    target = root / STORE_DIR / slot["file"]
    if not target.is_file():
        return [f"slot {slot_id}: changed frame is absent"]
    issues: list[str] = []
    if pixel_digest(target) != proof["frames"][key]["pixelDigest"]:
        issues.append(f"slot {slot_id}: frame differs from the proof pixelDigest")
    image = root / BASE_IMAGES_RELPATH / f"{key}.png"
    if not image.is_file() or image.read_bytes() != target.read_bytes():
        issues.append(f"slot {slot_id}: store frame differs from the tracked image")
    stamp = read_proof(target)
    if stamp is None or stamp.get("commit") != proof["captureCommit"]:
        issues.append(f"slot {slot_id}: frame stamp is not from the proof capture")
    shot_path = root / SHOT_REGISTRY_RELPATH / f"{key}.json"
    shot = read_json(shot_path) if shot_path.is_file() else {}
    if shot.get("commit") != proof["captureCommit"]:
        issues.append(f"slot {slot_id}: registry entry is not from the proof capture")
    if current_entry is None or current_entry.get("commit") != proof["captureCommit"]:
        issues.append(f"slot {slot_id}: manifest entry is not from the proof capture")
    return issues


def _same_as_base(root: Path, base: str, relpath: str, current: Path) -> bool:
    before = git_show_bytes(root, base, relpath)
    return before is not None and current.is_file() and current.read_bytes() == before


def _carrier_files(root: Path, slot: dict) -> dict[str, Path]:
    """Every tracked carrier file of one catalog slot, keyed by relpath."""
    key = str(slot["frame"])
    return {
        f"{STORE_DIR}/{slot['file']}": root / STORE_DIR / slot["file"],
        f"{BASE_IMAGES_RELPATH}/{key}.png": root / BASE_IMAGES_RELPATH / f"{key}.png",
        f"{SHOT_REGISTRY_RELPATH}/{key}.json": root
        / SHOT_REGISTRY_RELPATH
        / f"{key}.json",
    }


def _frame_carriers(root: Path, key: str) -> dict[str, Path]:
    """Registry carriers of a frame that has no catalog slot."""
    return {
        f"{BASE_IMAGES_RELPATH}/{key}.png": root / BASE_IMAGES_RELPATH / f"{key}.png",
        f"{SHOT_REGISTRY_RELPATH}/{key}.json": root
        / SHOT_REGISTRY_RELPATH
        / f"{key}.json",
    }


def _unchanged_slot_issues(
    root: Path, base: str, slot: dict, current_entry: dict | None, ctx: dict
) -> list[str]:
    key = str(slot["frame"])
    slot_id = str(slot["id"])
    base_entries = ctx["base_entries"]
    moved = ctx["moved"]
    frame_files = _frame_paths(key) | {f"{STORE_DIR}/{slot['file']}"}
    issues: list[str] = []
    files = _carrier_files(root, slot)
    moved_reported = False
    for relpath, current in files.items():
        if _same_as_base(root, base, relpath, current):
            continue
        if moved & frame_files:
            if not moved_reported:
                issues.append(
                    f"base moved for frame {key}: merge the base into the branch, "
                    "no recapture needed"
                )
                moved_reported = True
        else:
            issues.append(f"slot {slot_id}: {relpath} differs from {base}")
    if current_entry is None or current_entry != base_entries.get(slot_id):
        issues.append(f"slot {slot_id}: unchanged manifest entry differs from {base}")
    return issues


def _slot_issues(
    root: Path, base: str, slot: dict, current_entry: dict | None, ctx: dict
) -> list[str]:
    verdict = ctx["proof"]["frames"].get(str(slot["frame"]))
    if verdict is None:
        return _unverified_slot_issues(root, base, slot, current_entry, ctx)
    if verdict["changed"]:
        return _changed_slot_issues(
            root, slot, ctx["proof"], current_entry, ctx["moved"]
        )
    return _unchanged_slot_issues(root, base, slot, current_entry, ctx)


def _unverified_slot_issues(
    root: Path, base: str, slot: dict, current_entry: dict | None, ctx: dict
) -> list[str]:
    """A partial proof must still cover every slot the PR actually changed."""
    slot_id = str(slot["id"])
    key = str(slot["frame"])
    files = _carrier_files(root, slot)
    changed = any(
        not _same_as_base(root, base, relpath, current)
        for relpath, current in files.items()
    ) or current_entry != ctx["base_entries"].get(slot_id)
    if not changed:
        return []
    frame_files = _frame_paths(key) | {f"{STORE_DIR}/{slot['file']}"}
    if ctx["moved"] & frame_files:
        return [
            f"base moved for frame {key}: merge the base into the branch, "
            "no recapture needed"
        ]
    return [f"slot {slot_id}: changed without a verdict in the proof"]


def _slotless_frame_issues(
    root: Path, base: str, proof: dict, key: str, verdict: dict, moved: set[str]
) -> list[str]:
    """Verdicts for registry frames behind no catalog slot still bind files."""
    frame_files = _frame_paths(key)
    if verdict["changed"]:
        if moved & frame_files:
            return [
                f"base moved for changed frame {key}: merge the base into the "
                "branch, or recapture with --base"
            ]
        issues: list[str] = []
        image = root / BASE_IMAGES_RELPATH / f"{key}.png"
        if not image.is_file():
            issues.append(f"frame {key}: changed frame is absent")
        elif pixel_digest(image) != verdict["pixelDigest"]:
            issues.append(f"frame {key}: frame differs from the proof pixelDigest")
        shot_path = root / SHOT_REGISTRY_RELPATH / f"{key}.json"
        shot = read_json(shot_path) if shot_path.is_file() else {}
        if shot.get("commit") != proof["captureCommit"]:
            issues.append(f"frame {key}: registry entry is not from the proof capture")
        return issues
    issues = []
    reported = False
    for relpath, current in _frame_carriers(root, key).items():
        if _same_as_base(root, base, relpath, current):
            continue
        if moved & frame_files:
            if not reported:
                issues.append(
                    f"base moved for frame {key}: merge the base into the branch, "
                    "no recapture needed"
                )
                reported = True
        else:
            issues.append(f"frame {key}: {relpath} differs from {base}")
    return issues


def proof_issues(
    root: Path,
    base: str,
    changed: Iterable[str],
    deleted: Iterable[str] = (),
) -> list[str]:
    """Apply the four-register PR gate to the proof and the carrier files.

    A UI change needs a full proof; a carrier change without UI needs a proof
    of its changed slots; a registry-only or tool-only PR needs none. A proof
    attests which frames changed — verdicts are checked against the committed
    files, never against capture directories outside the repository.
    """
    paths = [path.replace("\\", "/") for path in changed]
    removed = [path.replace("\\", "/") for path in deleted]
    issues = _deletion_issues(removed)
    ui_changed = any(is_ui_change(path) for path in paths)
    carrier = {path for path in paths if _is_carrier_path(path)}
    catalog_changed = CATALOG_RELPATH in paths
    # A deleted proof is cleanup, not the proof of this PR.
    proof_paths = [
        path for path in paths if _is_proof_path(path) and path not in removed
    ]
    if not (ui_changed or carrier or catalog_changed or proof_paths):
        # Registry-only or tool-only PR: no proof, no carrier to compare.
        return issues

    if len(proof_paths) != 1:
        issues.append(
            "UI or store carrier changed without exactly one proof file "
            f"(found {len(proof_paths)})"
        )
        return issues

    proof = read_proof_file(root / proof_paths[0])
    if proof is None:
        raise ValueError(f"proof is absent: {proof_paths[0]}")
    slots = load_catalog(root)["slots"]
    issues.extend(_scope_issues(proof, ui_changed, slots))

    base_commit = git(root, "rev-parse", "--verify", base)
    moved = (
        set()
        if base_commit == proof["baseCommit"]
        else _base_moved_paths(root, proof, base)
    )
    base_manifest = git_show_json(root, base, MANIFEST_RELPATH)
    base_entries = (
        {str(entry["id"]): entry for entry in base_manifest.get("entries", [])}
        if base_manifest
        else {}
    )
    current_entries = {
        str(entry["id"]): entry
        for entry in read_json(root / MANIFEST_RELPATH).get("entries", [])
    }
    ctx = {"proof": proof, "base_entries": base_entries, "moved": moved}
    for slot in slots:
        issues.extend(
            _slot_issues(root, base, slot, current_entries.get(str(slot["id"])), ctx)
        )
    slotted = {str(slot["frame"]) for slot in slots}
    for key, verdict in proof["frames"].items():
        if key not in slotted:
            issues.extend(
                _slotless_frame_issues(root, base, proof, key, verdict, moved)
            )
    return sorted(set(issues))
