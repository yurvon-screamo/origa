"""Contracts and validation for the store screenshot folder (task #1778).

This module owns the carrier facts: the slot catalog, the manifest, the
comparison against the documentation frames and the ADR-068 media registry, and the
checks that bind a frame to the tree it was captured from. The CLI in
``store_screenshots.py`` uses it for preparation and validation.
"""

from __future__ import annotations

import hashlib
import json
import posixpath
import re
import subprocess
import tomllib
from pathlib import Path
from typing import Final, Iterable

from _store_screenshots_git import (
    diff_paths_between,
    git,
    git_show_bytes,
    git_show_json,
    git_show_text,
    object_present,
)
from _store_screenshots_png import (
    EMPTY_DIGEST,
    pixel_digest,
    pixel_digest_bytes,
    png_size,
    read_proof,
)
from _store_screenshots_proof import read_proof_file

SCHEMA: Final[int] = 1
STORE_DIR: Final[str] = "docs/store-screenshots"
CATALOG_RELPATH: Final[str] = f"{STORE_DIR}/catalog.json"
MANIFEST_RELPATH: Final[str] = f"{STORE_DIR}/manifest.json"
MANIFEST_DIR: Final[str] = f"{STORE_DIR}/manifest"
# One fragment per catalog slot (task #2834): the record is the whole file,
# so two branches touching different slots merge without a shared carrier.
# The field set is strict — a drifted fragment is a loud validation error.
FRAGMENT_FIELDS: Final[tuple[str, ...]] = (
    "id",
    "store",
    "file",
    "sha256",
    "bytes",
    "width",
    "height",
    "frame",
    "viewport",
    "locale",
    "channel",
    "proof",
    "capturedAt",
    "commit",
)
FEATURES_RELPATH: Final[str] = "end2end/documentation/features"
PROOFS_DIR: Final[str] = f"{STORE_DIR}/proofs"
STORE_README_RELPATH: Final[str] = f"{STORE_DIR}/README.md"
STORE_ASSETS_RELPATH: Final[str] = "docs/media/store-assets.json"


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


def fragment_relpath(slot_id: str) -> str:
    """Manifest fragment of a slot: ``manifest/<store>/<name>.json``.

    The slot id is ``<store>/<name>`` (e.g. ``app-store/iphone-home-ru``),
    so the fragment is ``manifest/app-store/iphone-home-ru.json``.
    """
    store, _, name = slot_id.partition("/")
    return f"{MANIFEST_DIR}/{store}/{name}.json"


def fragment_slot_id(relpath: str) -> str:
    """Slot id named by a fragment path (inverse of `fragment_relpath`)."""
    parts = relpath.replace("\\", "/").split("/")
    # [..., "manifest", "<store>", "<name>.json"]
    return f"{parts[-2]}/{parts[-1][: -len('.json')]}"


def manifest_fragment_paths(root: Path) -> dict[str, Path]:
    """Working-tree fragments keyed by the slot id their path names."""
    directory = root / MANIFEST_DIR
    if not directory.is_dir():
        return {}
    found: dict[str, Path] = {}
    for path in sorted(directory.glob("*/*.json")):
        found[fragment_slot_id(path.relative_to(root).as_posix())] = path
    return found


def read_manifest_entries(root: Path) -> dict[str, dict]:
    """Current manifest entries by slot id, from HEAD fragments only.

    The legacy single ``manifest.json`` in HEAD is no longer read here
    (PR1 of task #2834 deleted that carrier); `validate` flags its
    presence. The base reader below keeps the legacy fallback for bases
    predating PR1 — its removal condition is recorded in the task body.
    """
    entries: dict[str, dict] = {}
    for path in manifest_fragment_paths(root).values():
        entry = read_json(path)
        entries[str(entry.get("id"))] = entry
    return entries


def base_manifest_entries(root: Path, ref: str) -> dict[str, dict]:
    """Manifest entries at a git ref: fragments there, else legacy file."""
    listing = git(root, "ls-tree", "-r", "--name-only", ref, "--", MANIFEST_DIR)
    entries: dict[str, dict] = {}
    for relpath in listing.splitlines():
        if relpath.endswith(".json"):
            entry = git_show_json(root, ref, relpath)
            if entry is not None:
                entries[str(entry.get("id"))] = entry
    if entries:
        return entries
    legacy = git_show_json(root, ref, MANIFEST_RELPATH)
    if legacy is None:
        return {}
    return {str(entry["id"]): entry for entry in legacy.get("entries", [])}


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
    """Check one manifest row against its catalog slot and documentation frame."""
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
    shot = read_shot(root, frame_key)
    if shot is None:
        return issues + [f"slot {slot_id}: no documentation frame {frame_key}"]
    if shot.get("commit") and commit != shot["commit"]:
        issues.append(
            f"slot {slot_id}: capture commit differs from the documentation frame stamp"
        )
    target = root / STORE_DIR / slot["file"]
    if not target.is_file():
        return issues + [f"slot {slot_id}: frame file is absent: {slot['file']}"]

    digest = sha256_of(target)
    if digest != entry["sha256"]:
        issues.append(f"slot {slot_id}: frame sha256 differs from the manifest")
    if entry.get("bytes") != target.stat().st_size:
        issues.append(f"slot {slot_id}: frame size in bytes differs from the file")
    if digest != shot["sha256"]:
        issues.append(f"slot {slot_id}: frame drifted from the documentation frame")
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


def manifest_issues(
    root: Path, entries: dict[str, dict], slots: dict[str, dict]
) -> list[str]:
    """Check manifest fragments, orphan entries and legacy reuse."""
    issues: list[str] = []
    for slot_id, slot in slots.items():
        entry = entries.get(slot_id)
        if entry is None:
            issues.append(f"slot {slot_id}: no manifest fragment")
            continue
        if set(entry.keys()) != set(FRAGMENT_FIELDS):
            issues.append(
                f"slot {slot_id}: manifest fragment fields drifted "
                f"({sorted(entry.keys())} != {sorted(FRAGMENT_FIELDS)})"
            )
            continue
        issues.extend(entry_issues(root, slot_id, slot, entry))
    for slot_id in entries.keys() - slots.keys():
        issues.append(f"manifest entry {slot_id} has no catalog slot")

    legacy = legacy_shas(root)
    for entry in entries.values():
        if entry.get("sha256") in legacy:
            issues.append(
                f"entry {entry['id']}: a legacy CDN asset was reused as a frame"
            )
    return issues


def validate(root: Path) -> list[str]:
    """Check the carrier: catalog, files, fragments and registry agree."""
    issues, slots = catalog_slots(root, load_catalog(root))
    fragments = manifest_fragment_paths(root)
    legacy_path = root / MANIFEST_RELPATH
    if legacy_path.is_file():
        issues.append(
            f"legacy manifest present: {MANIFEST_RELPATH} — run prepare "
            "to write per-slot fragments"
        )
    if not fragments:
        return issues + [
            f"manifest fragments are absent: run prepare ({MANIFEST_DIR}/<store>/<slot>.json)"
        ]
    for slot_id, path in fragments.items():
        entry = read_json(path)
        if str(entry.get("id")) != slot_id:
            issues.append(
                f"manifest fragment {path.relative_to(root).as_posix()}: "
                f"entry id {entry.get('id')!r} does not match its path"
            )
        if slot_id not in slots:
            issues.append(f"manifest fragment {slot_id} has no catalog slot")
    return issues + manifest_issues(root, read_manifest_entries(root), slots)


def _diff_paths(
    root: Path, revision_range: str, diff_filter: str | None = None
) -> list[str]:
    """Paths of a git diff, optionally filtered by status."""
    command = ["diff", "--name-only"]
    if diff_filter:
        command.append(diff_filter)
    command.append(revision_range)
    return [line for line in git(root, *command).splitlines() if line]


def _frame_paths(root: Path, key: str) -> set[str]:
    return {frame_relpath(root, key)}


def _base_moved_paths(root: Path, proof: dict, base: str) -> set[str]:
    """Carrier paths changed between the proof base and the current base."""
    try:
        git(root, "cat-file", "-e", proof["baseCommit"] + "^{commit}")
    except subprocess.CalledProcessError as error:
        raise ValueError(
            f"proof baseCommit is not in this checkout: {proof['baseCommit']}"
        ) from error
    return set(_diff_paths(root, f"{proof['baseCommit']}..{base}"))


def _pixels_digest_at(root: Path, ref: str, relpaths: Iterable[str]) -> str | None:
    """Pixel digest of the first present carrier at `ref`; None if absent."""
    for relpath in relpaths:
        data = git_show_bytes(root, ref, relpath)
        if data is not None:
            return pixel_digest_bytes(data)
    return None


def _verdict_base_digest(root: Path, verdict: dict, key: str) -> str:
    """Pixels of the frame at the verdict's base commit.

    Schema 2 verdicts carry the digest; normalized schema 1 verdicts leave
    it unresolved and the gate computes it from the base tree (task #2834).
    A frame absent at the base (a new frame) digests as empty bytes.
    """
    digest = verdict.get("basePixelDigest")
    if digest:
        return str(digest)
    relpath = frame_relpath(root, key)
    legacy = f"docs/ui-screenshots/images/{Path(relpath).name}"
    found = _pixels_digest_at(root, str(verdict["baseCommit"]), (relpath, legacy))
    return found if found is not None else EMPTY_DIGEST


def _base_pixels_moved(
    root: Path,
    base: str,
    verdict: dict,
    key: str,
    relpaths: Iterable[str] | None = None,
) -> bool:
    """Whether the base ref's pixels for this frame left the verdict behind.

    A restamp (new bytes, same pixels) is not a move: only a pixel-digest
    change against `basePixelDigest` kills the verdict.
    """
    if relpaths is None:
        relpath = frame_relpath(root, key)
        relpaths = (relpath, f"docs/ui-screenshots/images/{Path(relpath).name}")
    now = _pixels_digest_at(root, base, tuple(relpaths))
    if now is None:
        return False
    return now != _verdict_base_digest(root, verdict, key)


def _master_restamped(root: Path, base: str, verdict: dict, relpath: str) -> bool:
    """Whether master bytes moved between the verdict base and `base`.

    The unchanged-verdict tolerance applies only to this case: master
    restamped the carrier (new bytes, same pixels). A branch-side restamp
    of an unchanged frame stays a US-17 finding ("differs from base") —
    unless master restamped the same carrier too, which this fact cannot
    distinguish from the branch restamp alone (declared remainder;
    pixels are still verified against verdict and base). The case arises
    in CI not only after a binary conflict resolved to the branch: it
    also fires for any unchanged frame whose carrier master restamped
    between the verdict base and the current base, including a
    deliberately older verdict base such as the mobile-short verdicts of
    uwuwu#2649 (baseCommit `0dc9989b6b`, PR base `19acb3cb8c`; only a
    source-digest restamp, uwuwu#2835, between them).
    Firing is not permission: choosing an old verdict base to mask a
    branch restamp is the rejected two-step (uwuwu#2862); without a
    master byte move a branch restamp stays a US-17 finding.
    """
    candidates = [relpath]
    if relpath.startswith(FEATURES_RELPATH):
        candidates.append(f"docs/ui-screenshots/images/{Path(relpath).name}")
    for candidate in candidates:
        before = git_show_bytes(root, str(verdict["baseCommit"]), candidate)
        now = git_show_bytes(root, base, candidate)
        if before is not None and now is not None:
            return before != now
    return False


def _is_proof_path(path: str) -> bool:
    return path.startswith(f"{PROOFS_DIR}/") and path.endswith(".json")


def _is_carrier_path(path: str) -> bool:
    """A path that holds frame bytes or a manifest fragment, not docs."""
    if path.startswith(f"{PROOFS_DIR}/") or path in (
        CATALOG_RELPATH,
        STORE_README_RELPATH,
    ):
        return False
    return path.startswith(f"{STORE_DIR}/") and (
        path.endswith(".png")
        or path == MANIFEST_RELPATH
        or (path.startswith(f"{MANIFEST_DIR}/") and path.endswith(".json"))
    )


INVENTORY_RELPATH: Final[str] = "end2end/documentation/inventory.toml"


def _screen_pattern_matches(pattern: str, screen: str) -> bool:
    """The documentation contract's matcher (`matchesScreenPattern`)."""
    return (
        screen.startswith(pattern[:-1]) if pattern.endswith("*") else pattern == screen
    )


def _inventory_states(root: Path) -> list[dict] | None:
    """The live inventory's states, or None when unreadable (fail-closed)."""
    try:
        with (root / INVENTORY_RELPATH).open("rb") as handle:
            data = tomllib.load(handle)
    except (OSError, tomllib.TOMLDecodeError):
        return None
    states = data.get("states")
    return states if isinstance(states, list) else None


def _store_slot_frames(root: Path) -> set[str] | None:
    """Frame keys of every catalog slot, or None when unreadable."""
    try:
        slots = load_catalog(root)["slots"]
    except Exception:  # noqa: BLE001 - unreadable catalog fails closed
        return None
    return {str(slot["frame"]) for slot in slots}


def _features_frame_claimed(
    key: str,
    states: list[dict] | None,
    slot_frames: set[str] | None,
) -> bool:
    """Whether an inventory state or a store slot claims this frame key.

    Mirrors `owningStatesForFrame` (end2end/shots/frames.ts): covered,
    non-alias, scenario, viewport and screen pattern. An unreadable
    inventory or catalog claims everything — fail-closed (uwuwu#2863).
    """
    if states is None or slot_frames is None or key in slot_frames:
        return True
    parts = key.split("--")
    if len(parts) < 4:
        return True
    scenario, viewport = parts[0], parts[-2]
    screen = "--".join(parts[1:-2])
    return any(
        state.get("status") == "covered"
        and "aliasOf" not in state
        and state.get("scenario") == scenario
        and viewport in state.get("viewports", [])
        and any(
            _screen_pattern_matches(str(pattern), screen)
            for pattern in state.get("screens", [])
        )
        for state in states
    )


def _deletion_issues(root: Path, removed: Iterable[str]) -> list[str]:
    """Guard frame deletions (uwuwu#2863).

    The store carrier stays absolutely undeletable. A documentation PNG
    may be deleted only when no live inventory state and no store slot
    claims it; every other path under the features tree stays loud.
    """
    states: list[dict] | None = None
    slot_frames: set[str] | None = None
    issues: list[str] = []
    for path in removed:
        if _is_proof_path(path) or path in (STORE_README_RELPATH, MANIFEST_RELPATH):
            continue
        if path.startswith(f"{STORE_DIR}/"):
            issues.append(f"deletion of {path} is not supported — restore the frame")
        elif path.startswith(f"{FEATURES_RELPATH}/"):
            if not path.endswith(".png"):
                issues.append(
                    f"deletion of {path} is not supported — restore the frame"
                )
                continue
            if states is None and slot_frames is None:
                states = _inventory_states(root)
                slot_frames = _store_slot_frames(root)
            key = posixpath.basename(path)[: -len(".png")]
            if _features_frame_claimed(key, states, slot_frames):
                issues.append(
                    f"deletion of {path} is not supported — restore the frame"
                )
    return issues


def _scope_issues(proof: dict, ui_changed: bool, slots: list[dict]) -> list[str]:
    issues: list[str] = []
    if ui_changed and proof["scope"] != "full":
        issues.append("a UI change needs scope=full")
    if not ui_changed and proof["scope"] not in ("full", "partial"):
        issues.append("a store-only change needs scope=full or partial")
    verdicts = list(proof["frames"].values())
    if any(verdict["captureCommit"] == verdict["baseCommit"] for verdict in verdicts):
        issues.append("proof captureCommit equals baseCommit — no new capture")
    elif (
        not verdicts
        and proof.get("captureCommit")
        and proof.get("captureCommit") == proof.get("baseCommit")
    ):
        issues.append("proof captureCommit equals baseCommit — no new capture")
    if proof["scope"] == "full":
        for slot in slots:
            if str(slot["frame"]) not in proof["frames"]:
                issues.append(f"proof has no verdict for frame {slot['frame']}")
    return issues


def _changed_slot_issues(
    root: Path,
    base: str,
    slot: dict,
    current_entry: dict | None,
    ctx: dict,
) -> list[str]:
    key = str(slot["frame"])
    slot_id = str(slot["id"])
    verdict = ctx["proof"]["frames"][key]
    relpaths = (
        f"{STORE_DIR}/{slot['file']}",
        frame_relpath(root, key),
        f"docs/ui-screenshots/images/{Path(frame_relpath(root, key)).name}",
    )
    if _base_pixels_moved(root, base, verdict, key, relpaths):
        return [
            f"base moved for changed frame {key}: merge the base into the branch, "
            "or recapture with --base"
        ]
    target = root / STORE_DIR / slot["file"]
    if not target.is_file():
        return [f"slot {slot_id}: changed frame is absent"]
    issues: list[str] = []
    if pixel_digest(target) != verdict["pixelDigest"]:
        issues.append(f"slot {slot_id}: frame differs from the proof pixelDigest")
    image = frame_image_path(root, key)
    if image is None or image.read_bytes() != target.read_bytes():
        issues.append(f"slot {slot_id}: store frame differs from the tracked image")
    stamp = read_proof(target)
    if stamp is None or stamp.get("commit") != verdict["captureCommit"]:
        issues.append(f"slot {slot_id}: frame stamp is not from the proof capture")
    shot = read_shot(root, key)
    if shot is None or shot.get("commit") != verdict["captureCommit"]:
        issues.append(
            f"slot {slot_id}: documentation frame is not from the proof capture"
        )
    if current_entry is None or current_entry.get("commit") != verdict["captureCommit"]:
        issues.append(f"slot {slot_id}: manifest entry is not from the proof capture")
    return issues


def _same_as_base(root: Path, base: str, relpath: str, current: Path) -> bool:
    before = git_show_bytes(root, base, relpath)
    if before is None and relpath.startswith(f"{FEATURES_RELPATH}/"):
        # Bases predating the documentation contour (uwuwu#1844) keep the
        # tracked frame at the legacy images path; a pure move is unchanged.
        before = git_show_bytes(
            root, base, f"docs/ui-screenshots/images/{Path(relpath).name}"
        )
    return before is not None and current.is_file() and current.read_bytes() == before


def _carrier_files(root: Path, slot: dict) -> dict[str, Path]:
    """Every tracked carrier file of one catalog slot, keyed by relpath."""
    key = str(slot["frame"])
    image = frame_image_path(root, key)
    return {
        f"{STORE_DIR}/{slot['file']}": root / STORE_DIR / slot["file"],
        frame_relpath(root, key): image
        if image is not None
        else root / frame_relpath(root, key),
    }


def _frame_carriers(root: Path, key: str) -> dict[str, Path]:
    """Documentation carriers of a frame that has no catalog slot."""
    image = frame_image_path(root, key)
    return {
        frame_relpath(root, key): image
        if image is not None
        else root / frame_relpath(root, key),
    }


def _unchanged_slot_issues(
    root: Path, base: str, slot: dict, current_entry: dict | None, ctx: dict
) -> list[str]:
    key = str(slot["frame"])
    slot_id = str(slot["id"])
    base_entries = ctx["base_entries"]
    verdict = ctx["proof"]["frames"][key]
    relpaths = (
        f"{STORE_DIR}/{slot['file']}",
        frame_relpath(root, key),
        f"docs/ui-screenshots/images/{Path(frame_relpath(root, key)).name}",
    )
    pixels_moved = _base_pixels_moved(root, base, verdict, key, relpaths)
    issues: list[str] = []
    moved_reported = False
    for relpath, current in _carrier_files(root, slot).items():
        if _same_as_base(root, base, relpath, current):
            continue
        if (
            current.is_file()
            and pixel_digest(current) == verdict["pixelDigest"]
            and not pixels_moved
            and _master_restamped(root, base, verdict, relpath)
        ):
            # Master restamped this carrier: bytes moved there, pixels did not.
            continue
        if pixels_moved:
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
        return _changed_slot_issues(root, base, slot, current_entry, ctx)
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
    frame_files = _frame_paths(root, key) | {f"{STORE_DIR}/{slot['file']}"}
    if ctx["moved"] & frame_files:
        return [
            f"base moved for frame {key}: merge the base into the branch, "
            "no recapture needed"
        ]
    return [f"slot {slot_id}: changed without a verdict in the proof"]


def _slotless_changed_issues(
    root: Path, base: str, key: str, verdict: dict
) -> list[str]:
    if _base_pixels_moved(root, base, verdict, key):
        return [
            f"base moved for changed frame {key}: merge the base into the "
            "branch, or recapture with --base"
        ]
    issues: list[str] = []
    image = frame_image_path(root, key)
    if image is None or not image.is_file():
        issues.append(f"frame {key}: changed frame is absent")
    elif pixel_digest(image) != verdict["pixelDigest"]:
        issues.append(f"frame {key}: frame differs from the proof pixelDigest")
    shot = read_shot(root, key)
    if shot is None or shot.get("commit") != verdict["captureCommit"]:
        issues.append(f"frame {key}: documentation frame is not from the proof capture")
    return issues


def _slotless_unchanged_issues(
    root: Path, base: str, key: str, verdict: dict
) -> list[str]:
    issues: list[str] = []
    pixels_moved = _base_pixels_moved(root, base, verdict, key)
    for relpath, current in _frame_carriers(root, key).items():
        if _same_as_base(root, base, relpath, current):
            continue
        if pixels_moved:
            message = (
                f"base moved for frame {key}: merge the base into the branch, "
                "no recapture needed"
            )
            if message not in issues:
                issues.append(message)
            continue
        if (
            current.is_file()
            and pixel_digest(current) == verdict["pixelDigest"]
            and _master_restamped(root, base, verdict, relpath)
        ):
            continue
        issues.append(f"frame {key}: {relpath} differs from {base}")
    return issues


def _slotless_frame_issues(
    root: Path, base: str, proof: dict, key: str, verdict: dict
) -> list[str]:
    """Verdicts for registry frames behind no catalog slot still bind files."""
    if verdict["changed"]:
        return _slotless_changed_issues(root, base, key, verdict)
    return _slotless_unchanged_issues(root, base, key, verdict)


def _schema1_touch_issues(
    root: Path, base: str, proof: dict, proof_path: str
) -> list[str]:
    """Transition rule (task #2834 slice 1): a schema 1 proof is an anchor
    only while untouched; a PR that touches its proof must bring schema 2,
    so the global-proof conflict class cannot ride in on an old-branch
    proof file."""
    if proof.get("sourceSchema") != 1:
        return []
    current_bytes = (root / proof_path).read_bytes()
    if git_show_bytes(root, base, proof_path) == current_bytes:
        return []
    return [
        f"proof {proof_path} is schema 1 and changed — "
        "recapture so the proof is written as schema 2"
    ]


def _reference_moved_paths(
    root: Path, base: str, proof: dict, base_commit: str
) -> set[str]:
    """Validate verdict base commits; path-moved set for unverified slots.

    The reference base is the smallest baseCommit string (lexicographic,
    not chronological — both branches of an unverified finding are red);
    verified slots judge per-frame pixel digests instead.
    """
    verdicts = list(proof["frames"].values())
    legacy_base = proof.get("baseCommit")
    known_bases = {str(verdict["baseCommit"]) for verdict in verdicts}
    if legacy_base and not known_bases:
        known_bases = {str(legacy_base)}
    for known in sorted(known_bases):
        try:
            git(root, "cat-file", "-e", known + "^{commit}")
        except subprocess.CalledProcessError as error:
            raise ValueError(
                f"proof baseCommit is not in this checkout: {known}"
            ) from error
    if not known_bases:
        return set()
    reference_base = min(known_bases)
    if base_commit == reference_base:
        return set()
    return _base_moved_paths(root, {"baseCommit": reference_base}, base)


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
    issues = _deletion_issues(root, removed)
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
    touch_issues = _schema1_touch_issues(root, base, proof, proof_paths[0])
    if touch_issues:
        return sorted(set(issues + touch_issues))
    slots = load_catalog(root)["slots"]
    issues.extend(_scope_issues(proof, ui_changed, slots))

    base_commit = git(root, "rev-parse", "--verify", base)
    moved = _reference_moved_paths(root, base, proof, base_commit)
    base_entries = base_manifest_entries(root, base)
    current_entries = read_manifest_entries(root)
    ctx = {"proof": proof, "base_entries": base_entries, "moved": moved}
    for slot in slots:
        issues.extend(
            _slot_issues(root, base, slot, current_entries.get(str(slot["id"])), ctx)
        )
    slotted = {str(slot["frame"]) for slot in slots}
    for key, verdict in proof["frames"].items():
        if key not in slotted:
            issues.extend(_slotless_frame_issues(root, base, proof, key, verdict))
    return sorted(set(issues))


# --- Reproducibility from HEAD (task #2306) ---------------------------------
# A slot is reproducible when neither its capture inputs nor a visual core/UI
# input changed between its anchor tree and HEAD. The anchor is the latest
# committed proof verdict for the frame, falling back to the manifest commit.

# Descriptor projection of the documentation inventory (uwuwu#1844
# re-points the #2306 start set from the demolished catalog.ts).
END2END_CATALOG: Final[str] = "end2end/shots/inventory.generated.ts"
SHOTS_CLI: Final[str] = "end2end/scripts/shots.ts"
SCENARIOS_DIR: Final[str] = "end2end/shots/scenarios"
PRESETS_DIR: Final[str] = "end2end/shots/presets"
# Shared harness files every capture runs through, re-derived on the tree
# after #2182 (capture-selective.ts and proof.ts included).
SHARED_INPUTS: Final[tuple[str, ...]] = (
    "end2end/shots/inventory.generated.ts",
    "end2end/shots/inventory-toml.ts",
    "end2end/documentation/inventory.toml",
    "end2end/scripts/gen-inventory.ts",
    "end2end/shots/scenario.ts",
    "end2end/shots/types.ts",
    "end2end/shots/pin.ts",
    "end2end/shots/viewports.ts",
    "end2end/shots/config.ts",
    "end2end/shots/bundle.ts",
    "end2end/shots/capture.ts",
    "end2end/shots/capture-selective.ts",
    "end2end/shots/proof.ts",
    "end2end/shots/runner.ts",
    "end2end/shots/session.ts",
    "end2end/shots/seed.ts",
    "end2end/shots/manifest.ts",
    "end2end/shots/frames.ts",
    "end2end/shots/preflight.ts",
)
# Barrels are closure leaves: following their imports would pull every
# scenario and preset into every slot, voiding the per-scenario cost bound.
# `end2end/pages/index.ts` is NOT a leaf: directory imports (`../pages`)
# reach page objects only through its re-exports, so they expand.
BARREL_LEAVES: Final[frozenset[str]] = frozenset(
    {
        f"{SCENARIOS_DIR}/index.ts",
        f"{PRESETS_DIR}/index.ts",
        f"{PRESETS_DIR}/registry.ts",
    }
)
IMPORT_RE: Final[re.Pattern[str]] = re.compile(
    r"""(?:\bfrom\s+|\bimport\s+)["']([^"']+)["']"""
)


def _descriptor_block(text: str, scenario: str) -> str | None:
    """The `descriptors` block of one scenario, brace-matched."""
    escaped = re.escape(scenario)
    match = re.search(
        r'(?:^|\n)\s*(?:"' + escaped + r'"|' + escaped + r")\s*:\s*\{",
        text,
    )
    if match is None:
        return None
    depth = 0
    quote: str | None = None
    for index in range(match.end() - 1, len(text)):
        char = text[index]
        if quote is not None:
            if char == quote and text[index - 1] != "\\":
                quote = None
        elif char in "\"'`":
            quote = char
        elif char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return text[match.end() - 1 : index + 1]
    return None


def preset_id(text: str | None, scenario: str) -> str | None:
    """Preset id declared for a scenario in the descriptors text, if any.

    Accepts both the hand-written shape (`preset: "x"`) and the generated
    projection (`"preset": "x"`, uwuwu#1844).
    """
    if text is None:
        return None
    block = _descriptor_block(text, scenario)
    if block is None:
        return None
    match = re.search(r"""["']?preset["']?\s*:\s*["']([^"']+)["']""", block)
    return match.group(1) if match else None


def preset_relpath(preset: str) -> str:
    return f"{PRESETS_DIR}/{preset}.ts"


def _resolve_candidates(importer: str, spec: str) -> list[str]:
    """Relative spec to candidate paths in resolution order.

    A file spec resolves to itself; an extensionless spec tries the sibling
    file first (`./x.page` → `x.page.ts`), then the directory barrel
    (`../pages` → `pages/index.ts`, whose re-exports the closure expands).
    """
    if not spec.startswith("."):
        return []
    base = posixpath.normpath(posixpath.join(posixpath.dirname(importer), spec))
    if base == ".." or base.startswith("../"):
        return []
    if base.endswith((".ts", ".tsx", ".js", ".json")):
        return [base]
    return [f"{base}.ts", f"{base}/index.ts"]


def _cached_text(root: Path, ref: str, path: str, cache: dict) -> str | None:
    key = (ref, path)
    if key not in cache:
        cache[key] = git_show_text(root, ref, path)
    return cache[key]


def _expand_spec(
    root: Path,
    ref: str,
    importer: str,
    spec: str,
    state: dict,
) -> None:
    """Push the first present resolution candidate of one import spec."""
    for target in _resolve_candidates(importer, spec):
        if target.endswith(".test.ts") or target in state["seen"]:
            continue
        if _cached_text(root, ref, target, state["cache"]) is not None:
            state["stack"].append(target)
            return


def _import_closure(
    root: Path, ref: str, starts: Iterable[str], cache: dict
) -> set[str]:
    """Transitive relative imports from the start set in one tree."""
    state: dict = {"cache": cache, "seen": set(), "stack": list(starts)}
    seen: set[str] = state["seen"]
    stack: list[str] = state["stack"]
    while stack:
        path = stack.pop()
        if path in seen or path.endswith(".test.ts"):
            continue
        text = _cached_text(root, ref, path, cache)
        if text is None:
            continue
        seen.add(path)
        if path in BARREL_LEAVES:
            continue
        for spec in IMPORT_RE.findall(text):
            _expand_spec(root, ref, path, spec, state)
    return seen


def _slot_starts(scenario: str, preset: str | None) -> set[str]:
    starts = set(SHARED_INPUTS)
    starts.add(SHOTS_CLI)
    starts.add(f"{SCENARIOS_DIR}/{scenario}.ts")
    if preset:
        starts.add(preset_relpath(preset))
    return starts


def _proof_records(root: Path) -> list[tuple[str, dict]]:
    """Committed proofs as (relpath, payload); a damaged proof is loud."""
    directory = root / PROOFS_DIR
    if not directory.is_dir():
        return []
    records: list[tuple[str, dict]] = []
    for path in sorted(directory.glob("*.json")):
        proof = read_proof_file(path)
        if proof is not None:
            records.append((f"{PROOFS_DIR}/{path.name}", proof))
    return records


def slot_anchor(
    root: Path, frame: str, manifest_commit: str, proofs: list[tuple[str, dict]]
) -> str | None:
    """Effective anchor: first candidate present in this checkout.

    Proof candidates order totally by capturedAt desc, captureCommit desc,
    then proof path desc; the manifest commit is the last fallback. Absent
    proof candidates are skipped silently; None means no anchor at all.
    """
    candidates = []
    for relpath, proof in proofs:
        verdict = proof["frames"].get(frame)
        if verdict is None:
            continue
        # Normalized proofs carry both facts per verdict; the top-level
        # fallback keeps a raw legacy shape readable.
        candidates.append(
            (
                str(verdict.get("capturedAt") or proof.get("capturedAt", "")),
                str(verdict.get("captureCommit") or proof.get("captureCommit", "")),
                relpath,
            )
        )
    candidates.sort(reverse=True)
    ordered = [commit for _, commit, _ in candidates]
    if manifest_commit:
        ordered.append(manifest_commit)
    for commit in ordered:
        if object_present(root, commit):
            return commit
    return None


def _slot_touched_inputs(
    root: Path,
    scenario: str,
    anchor: str,
    caches: dict,
) -> list[str]:
    """Changed paths since the anchor that are inputs of this scenario.

    The preset is read on HEAD and on the anchor; inputs are the union.
    `caches` carries the text/closure/diff memo dicts across slots.
    """
    inputs: set[str] = set()
    for ref in ("HEAD", anchor):
        preset = preset_id(
            _cached_text(root, ref, END2END_CATALOG, caches["text"]), scenario
        )
        starts = _slot_starts(scenario, preset)
        key = (ref, tuple(sorted(starts)))
        if key not in caches["closure"]:
            caches["closure"][key] = _import_closure(root, ref, starts, caches["text"])
        inputs |= caches["closure"][key]
    if anchor not in caches["diff"]:
        caches["diff"][anchor] = diff_paths_between(root, anchor)
    return sorted(
        path
        for path in caches["diff"][anchor]
        if path in inputs or is_visual_input(path)
    )


def reproducibility_issues(root: Path) -> list[str]:
    """Red per slot whose capture inputs changed since its anchor tree.

    Diff-only PR gates miss a slot captured from code that later changed on
    master; this check compares the anchor tree with HEAD directly, so it
    fires even when the PR diff never touched the slot. Unreachable anchors
    alone are not a finding — only changed inputs are.
    """
    entries = read_manifest_entries(root)
    if not entries:
        return []
    proofs = _proof_records(root)
    caches: dict = {"text": {}, "closure": {}, "diff": {}}
    issues: list[str] = []
    for slot in load_catalog(root)["slots"]:
        slot_id = str(slot["id"])
        frame = str(slot["frame"])
        scenario = frame.split("--", 1)[0]
        entry = entries.get(slot_id)
        manifest_commit = str(entry.get("commit", "")) if entry else ""
        anchor = slot_anchor(root, frame, manifest_commit, proofs)
        if anchor is None:
            issues.append(
                f"slot {slot_id}: no anchor commit in this checkout - "
                "recapture the slot"
            )
            continue
        touched = _slot_touched_inputs(root, scenario, anchor, caches)
        if touched:
            shown = ", ".join(touched[:5])
            extra = f" (+{len(touched) - 5} more)" if len(touched) > 5 else ""
            issues.append(
                f"slot {slot_id}: not reproducible from {anchor[:8]} - "
                f"capture inputs changed: {shown}{extra}"
            )
    return sorted(set(issues))
