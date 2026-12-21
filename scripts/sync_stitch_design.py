#!/usr/bin/env python3
"""Sync a Stitch DESIGN_V2 project into ./design (full VFS mirror + PNG renders).

The remote Stitch MCP v2 is the transport: canvas_list discovers screen nodes,
file_list/file_get mirror the whole project VFS (screens, components,
tailwind.config.js, DESIGN.md, ...). Mirroring everything matters: screens
reference ../../tailwind.config.js, and without the design tokens their
renders come out unstyled (white inputs, missing pill fills). DESIGN_V2
screens have no stored screenshot file (the canvas renders their HTML live),
so after downloading this script renders every canvas screen (any canvas
node whose sourceUri ends in .html, whatever prefix the generator used —
screens/, html/, ... — outside documentation/ and bdd/ in this copy;
non-canvas .html files under screens/ or html/ are ignored)
sequentially in ONE
headless Chromium process (CDP over --remote-debugging-pipe; its HTTP cache
serves the CDN/fonts across screens) and caches the PNG next to the HTML.
Rendering needs
network access (Tailwind CDN + Google Fonts referenced by the screens).
Re-runs skip screens whose HTML hash is unchanged (design/manifest.json).
An unchanged-content run is a no-op for git (uwuwu#2627, foilcap#2626): manifest.json
and INDEX.md are not rewritten, so previous etag/syncedAt values survive;
a screen whose htmlSha256 matches the old manifest keeps its previous
etag (Stitch hands out fresh node etags for unchanged HTML).

Auth: STITCH_API_KEY from the environment (Stitch Settings -> API Keys).
Fallback for interactive shells: an `export STITCH_API_KEY=...` line in
~/.bashrc is used when the variable is not set in the environment.

Usage (from the repository root):
    python3 scripts/sync_stitch_design.py [--project ID] [--out design]
                                          [--dry-run] [--force] [--no-render]
                                          [--only SUBSTR]
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import re
import select
import shutil
import sys
import tempfile
import time
import urllib.request
from datetime import datetime, timezone
from pathlib import Path, PurePosixPath

MCP_V2_URL = "https://stitch.googleapis.com/mcp/v2"
DEFAULT_PROJECT_ID = "12041964276445551044"  # origa
SCREEN_PREFIXES = ("screens/", "html/")
HTML_SUFFIX = ".html"
# Origa adaptation: the «План и факт» documentation block pairs every etalon
# with a fact frame captured at the e2e viewports (end2end/shots/viewports.ts:
# desktop 1280x800, mobile 390x844). Stitch canvas nodes are taller (screen
# height >= 884), so render the etalon at the viewport height for its width
# instead of the node height: the plan PNG has the same dimensions as the
# viewport fact frame.
VIEWPORT_RENDER_HEIGHTS = {1280: 800, 390: 844}
# Copied from foilcap design/sync.py — itself a vendored copy of
# uwuwu-agent design/sync.py (uwuwu#2394; filter generalization ported in
# uwuwu#2459; no-op finalize and manifest shape healing from foilcap#2626)
# — with the origa adaptations: the default project above, these
# exclusions, and the home under scripts/ (the two source repos keep the
# script at design/sync.py; here design/ holds generated artifacts only, so
# the whole tree stays out of the formatter scope). documentation/ and bdd/
# in the Stitch VFS are our own uploaded mirror of the in-repo e2e contour
# (end2end/documentation and end2end/bdd/features, uploaded 2026-12-20) —
# mirroring them back into design/ would duplicate the contour
# byte-for-byte; the repo copy stays the source of truth for those trees.
DOWNLOAD_SKIP_PREFIXES = ("documentation/", "bdd/")


def api_key() -> str:
    key = os.environ.get("STITCH_API_KEY")
    if key:
        return key
    bashrc = Path.home() / ".bashrc"
    try:
        text = bashrc.read_text(errors="replace")
    except OSError:
        text = ""
    match = re.search(r"export STITCH_API_KEY=(?:'([^']+)'|\"([^\"]+)\"|(\S+))", text)
    if match:
        print("warning: STITCH_API_KEY taken from ~/.bashrc fallback", file=sys.stderr)
        return next(g for g in match.groups() if g)
    raise SystemExit(
        "STITCH_API_KEY is not set. Create a key in Stitch Settings -> API Keys "
        "and export it (value must not be committed to the repo)."
    )


class Mcp:
    """Minimal JSON-RPC tools/call client for the remote Stitch MCP v2."""

    def __init__(self, key: str) -> None:
        self.key = key

    def call(self, name: str, arguments: dict, timeout: int = 120):
        if not MCP_V2_URL.startswith("https://"):
            raise RuntimeError(f"refusing non-https MCP endpoint: {MCP_V2_URL}")
        body = json.dumps(
            {
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {"name": name, "arguments": arguments},
            }
        ).encode()
        req = urllib.request.Request(MCP_V2_URL, data=body, method="POST")
        req.add_header("Content-Type", "application/json")
        req.add_header("Accept", "application/json, text/event-stream")
        req.add_header("X-Goog-Api-Key", self.key)
        with urllib.request.urlopen(req, timeout=timeout) as resp:  # nosec B310 -- fixed https endpoint constant, guarded above
            raw = resp.read().decode(errors="replace")
        for line in reversed(raw.splitlines()):
            line = line.strip()
            if line.startswith("data:"):
                line = line[5:].strip()
            if line.startswith("{"):
                try:
                    return self._payload(json.loads(line))
                except json.JSONDecodeError:
                    continue
        raise RuntimeError(f"empty/invalid MCP response for {name}")

    @staticmethod
    def _payload(envelope: dict):
        result = envelope.get("result", {})
        if result.get("isError"):
            raise RuntimeError(f"MCP error: {json.dumps(result)[:500]}")
        structured = result.get("structuredContent")
        if isinstance(structured, (dict, list)):
            return structured
        for item in result.get("content", []):
            if isinstance(item, dict) and "text" in item:
                try:
                    return json.loads(item["text"])
                except json.JSONDecodeError:
                    return item["text"]
        return result


def list_values(payload, *keys: str) -> list:
    """First list found under any of keys, else any list-of-dicts value."""
    if isinstance(payload, list):
        return payload
    if isinstance(payload, dict):
        for key in keys:
            if isinstance(payload.get(key), list):
                return payload[key]
    return []


def entry_path(entry: dict) -> str:
    return entry.get("path") or entry.get("sourceUri") or entry.get("name") or ""


def _page_token(payload) -> str | None:
    return payload.get("nextPageToken") if isinstance(payload, dict) else None


def _list_directory(mcp: Mcp, project_id: str, directory: str) -> list:
    """All entries of one VFS directory, following pagination."""
    args = {"projectId": project_id, "pageSize": 200}
    if directory:
        args["directoryPath"] = directory
    payload = mcp.call("file_list", args)
    entries = list_values(payload, "fileEntries", "files", "entries")
    token = _page_token(payload)
    while token:
        page = mcp.call("file_list", {**args, "pageToken": token})
        entries += list_values(page, "fileEntries", "files", "entries")
        token = _page_token(page)
    return entries


def _entry_is_dir(entry: dict, path: str) -> bool:
    return (
        entry.get("isDirectory") is True
        or entry.get("type") == "DIRECTORY"
        or "." not in PurePosixPath(path).name
    )


def _classify_entries(entries: list, queue: list[str], files: list[str]) -> None:
    for entry in entries:
        if not isinstance(entry, dict):
            continue
        path = entry_path(entry)
        if not path:
            continue
        (queue if _entry_is_dir(entry, path) else files).append(path)


def walk_files(mcp: Mcp, project_id: str) -> list[str]:
    """All VFS file paths via recursive file_list (dirs have no dot in basename)."""
    files: list[str] = []
    queue = [""]
    visited: set[str] = set()
    while queue:
        directory = queue.pop(0)
        if directory in visited:
            continue
        visited.add(directory)
        try:
            entries = _list_directory(mcp, project_id, directory)
        except Exception as exc:  # not a directory / leaf entry
            print(f"warning: file_list({directory!r}) failed: {exc}", file=sys.stderr)
            continue
        _classify_entries(entries, queue, files)
    return sorted(set(files))


def download_files(mcp: Mcp, project_id: str, paths: list[str], out_dir: Path) -> None:
    for start in range(0, len(paths), 50):
        batch = paths[start : start + 50]
        payload = mcp.call("file_get", {"projectId": project_id, "paths": batch})
        entries = list_values(payload, "fileEntries", "files", "entries")
        by_path = {entry_path(e): e for e in entries if isinstance(e, dict)}
        for path in batch:
            entry = by_path.get(path)
            if entry is None:
                print(f"warning: no content returned for {path}", file=sys.stderr)
                continue
            target = safe_join(out_dir, path)
            target.parent.mkdir(parents=True, exist_ok=True)
            content = entry.get("content")
            if content is not None:
                target.write_text(content, encoding="utf-8")
            elif entry.get("data"):
                target.write_bytes(base64.b64decode(entry["data"]))
            else:
                print(f"warning: empty entry for {path}", file=sys.stderr)


def safe_join(root: Path, rel: str) -> Path:
    parts = [p for p in PurePosixPath(rel).parts if p not in ("..", "/", "")]
    return root.joinpath(*parts)


def find_chromium(explicit: str | None) -> str:
    candidates = [
        explicit,
        os.environ.get("CHROMIUM_BIN"),
        shutil.which("chromium"),
        shutil.which("google-chrome"),
        shutil.which("chromium-browser"),
    ]
    for cand in candidates:
        if cand and shutil.which(cand) is not None or (cand and Path(cand).exists()):
            return cand  # type: ignore[return-value]
    raise SystemExit("no chromium binary found (install chromium or pass --chromium)")


def render_index(
    out_dir: Path, project_id: str, synced_at: str, screens: dict[str, dict]
) -> str:
    """INDEX.md text (pure): gallery of every screen with its PNG."""
    lines = [
        "# Эталоны Stitch — все экраны",
        "",
        f"Автосборка `design/sync.py` (проект `{project_id}`, синк {synced_at}).",
        "Файл генерируется при содержательном изменении синка — правки вручную сотрутся.",
        f"Экранов: {len(screens)}.",
        "",
    ]
    for uri in sorted(screens):
        entry = screens[uri]
        title = entry.get("title") or uri
        png_rel = entry.get("png")
        lines.append(f"## {title}")
        lines.append("")
        if png_rel and (out_dir / png_rel).exists():
            lines.append(f"![{title}]({png_rel})")
            lines.append("")
        lines.append(f"- HTML: [`{uri}`]({uri})")
        lines.append(f"- Размер кадра: {entry.get('width')}x{entry.get('height')}")
        if entry.get("etag"):
            lines.append(f"- etag ноды: `{entry['etag']}`")
        lines.append(f"- sha256 HTML: `{str(entry.get('htmlSha256', ''))[:12]}...`")
        lines.append("")
    return "\n".join(lines)


def write_index(
    out_dir: Path, project_id: str, synced_at: str, screens: dict[str, dict]
) -> Path:
    """Auto-generated gallery: every screen with its PNG in one markdown file."""
    index_path = out_dir / "INDEX.md"
    index_path.write_text(
        render_index(out_dir, project_id, synced_at, screens), encoding="utf-8"
    )
    return index_path


class ChromiumCDP:
    """One Chromium process for all renders, driven over CDP (--remote-debugging-pipe).

    A single browser keeps its HTTP cache (Tailwind CDN, Google Fonts) across
    screens, so the expensive downloads happen once per run instead of per
    screen. Protocol: JSON messages terminated by NUL on fds 3 (commands in)
    and 4 (responses/events out). Stdlib only.
    """

    def __init__(self, binary: str) -> None:
        self.binary = binary
        self.pid: int | None = None
        self.session_id: str | None = None
        self._next_id = 1
        self._buf = b""
        self._events: list[dict] = []
        self._wfd: int | None = None
        self._rfd: int | None = None
        self._profile: str | None = None

    def __enter__(self) -> "ChromiumCDP":
        self._profile = tempfile.mkdtemp(prefix="stitch-sync-chromium-")
        cmd_r, cmd_w = os.pipe()
        resp_r, resp_w = os.pipe()
        null_fd = os.open(os.devnull, os.O_RDWR)
        # posix_spawn dup2 actions put the pipe ends on fds 3/4 in the child.
        # (subprocess preexec/pass_fds interop was verified to close them.)
        actions = [
            (os.POSIX_SPAWN_DUP2, cmd_r, 3),
            (os.POSIX_SPAWN_DUP2, resp_w, 4),
            (os.POSIX_SPAWN_DUP2, null_fd, 0),
            (os.POSIX_SPAWN_DUP2, null_fd, 1),
            (os.POSIX_SPAWN_DUP2, null_fd, 2),
        ]
        argv = [
            self.binary,
            "--headless",
            "--disable-gpu",
            "--no-sandbox",
            "--no-zygote",
            "--hide-scrollbars",
            "--remote-debugging-pipe",
            f"--user-data-dir={self._profile}",
            "about:blank",
        ]
        self.pid = os.posix_spawnp(self.binary, argv, os.environ, file_actions=actions)
        os.close(cmd_r)
        os.close(resp_w)
        os.close(null_fd)
        self._wfd, self._rfd = cmd_w, resp_r
        os.set_blocking(resp_r, False)
        try:
            target = self._call("Target.createTarget", {"url": "about:blank"})[
                "targetId"
            ]
            self.session_id = self._call(
                "Target.attachToTarget", {"targetId": target, "flatten": True}
            )["sessionId"]
            self._call("Page.enable", {}, session=True)
            self._call("Runtime.enable", {}, session=True)
        except Exception:
            self.__exit__()  # __enter__ failed: do not leak browser/profile/fds
            raise
        return self

    def _reap(self, timeout: float) -> bool:
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            done, _ = os.waitpid(self.pid, os.WNOHANG)  # type: ignore[arg-type]
            if done == self.pid:
                return True
            time.sleep(0.1)
        return False

    def _terminate_browser(self) -> None:
        if self.pid is None:
            return
        try:
            os.kill(self.pid, 15)  # SIGTERM
        except ProcessLookupError:
            return
        if self._reap(timeout=5):
            return
        try:
            os.kill(self.pid, 9)  # SIGKILL
            os.waitpid(self.pid, 0)
        except (ProcessLookupError, ChildProcessError):
            pass

    def _close_pipes(self) -> None:
        for fd in (self._wfd, self._rfd):
            if fd is None:
                continue
            try:
                os.close(fd)
            except OSError:
                pass

    def __exit__(self, *exc: object) -> None:
        self._terminate_browser()
        self._close_pipes()
        if self._profile:
            shutil.rmtree(self._profile, ignore_errors=True)

    def _send(self, obj: dict) -> None:
        data = json.dumps(obj).encode() + b"\x00"
        view = memoryview(data)
        while view:
            written = os.write(self._wfd, view)  # type: ignore[arg-type]
            view = view[written:]

    def _read_one(self, timeout: float) -> dict:
        deadline = time.monotonic() + timeout
        while b"\x00" not in self._buf:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError("timed out waiting for Chromium CDP message")
            ready, _, _ = select.select([self._rfd], [], [], remaining)  # type: ignore[arg-type]
            if not ready:
                continue
            chunk = os.read(self._rfd, 65536)  # type: ignore[arg-type]
            if not chunk:
                raise RuntimeError("Chromium CDP pipe closed (browser died)")
            self._buf += chunk
        raw, self._buf = self._buf.split(b"\x00", 1)
        return json.loads(raw)

    def _call(
        self, method: str, params: dict, session: bool = False, timeout: float = 60
    ) -> dict:
        msg_id = self._next_id
        self._next_id += 1
        obj: dict = {"id": msg_id, "method": method, "params": params}
        if session:
            obj["sessionId"] = self.session_id
        self._send(obj)
        while True:
            msg = self._read_one(timeout)
            if msg.get("id") == msg_id:
                if "error" in msg:
                    raise RuntimeError(f"CDP {method} failed: {msg['error']}")
                return msg.get("result", {})
            self._events.append(msg)

    def _wait_event(self, method: str, timeout: float = 60) -> None:
        for i, event in enumerate(self._events):
            if event.get("method") == method:
                del self._events[i]
                return
        deadline = time.monotonic() + timeout
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError(f"timed out waiting for {method}")
            msg = self._read_one(remaining)
            if msg.get("method") == method:
                return
            self._events.append(msg)

    def render(self, html: Path, png: Path, width: int, height: int) -> None:
        self._call(
            "Emulation.setDeviceMetricsOverride",
            {"width": width, "height": height, "deviceScaleFactor": 1, "mobile": False},
            session=True,
        )
        self._events = [
            e for e in self._events if e.get("method") != "Page.loadEventFired"
        ]
        self._call("Page.navigate", {"url": html.resolve().as_uri()}, session=True)
        self._wait_event("Page.loadEventFired", timeout=60)
        try:
            self._call(
                "Runtime.evaluate",
                {
                    "expression": "document.fonts ? "
                    "document.fonts.ready.then(() => document.fonts.status) : 'loaded'",
                    "awaitPromise": True,
                    "timeout": 10000,
                },
                session=True,
                timeout=15,
            )
        except Exception as exc:
            # fonts settle is best-effort; screenshot below still captures layout
            print(
                f"warning: fonts.ready settle failed for {html}: {exc}", file=sys.stderr
            )
        time.sleep(0.3)  # Tailwind Play CDN injects generated styles around load
        shot = self._call("Page.captureScreenshot", {"format": "png"}, session=True)
        png.parent.mkdir(parents=True, exist_ok=True)
        png.write_bytes(base64.b64decode(shot["data"]))


def collect_plan(mcp: Mcp, project_id: str, only: str):
    """Canvas screens + download list for one project (prints the plan)."""
    canvas = mcp.call("canvas_list", {"projectId": project_id, "pageSize": 200})
    nodes = list_values(canvas, "nodes", "canvasNodes", "items", "screens")
    canvas_by_uri = {
        n["sourceUri"]: n
        for n in nodes
        if isinstance(n, dict)
        and str(n.get("sourceUri", "")).endswith(HTML_SUFFIX)
        and not str(n.get("sourceUri", "")).startswith(DOWNLOAD_SKIP_PREFIXES)
    }
    print(
        f"project {project_id}: {len(nodes)} canvas nodes, "
        f"{len(canvas_by_uri)} screens on canvas"
    )
    all_files = walk_files(mcp, project_id)
    html_count = sum(1 for p in all_files if p.endswith(HTML_SUFFIX))
    print(f"VFS files: {len(all_files)} ({html_count} html)")
    # Only .html placed on the canvas are rendered, whatever the prefix
    # (outside documentation/ and bdd/ in this copy). Non-canvas .html under
    # SCREEN_PREFIXES (old variants carried over by project remix/migration,
    # invisible in the Stitch UI) are ignored: not downloaded, not rendered,
    # not in manifest/INDEX. Non-canvas .html elsewhere (components/) keeps
    # being mirrored, just not rendered.
    screen_files = [
        p
        for p in all_files
        if p.endswith(HTML_SUFFIX)
        and not p.startswith(DOWNLOAD_SKIP_PREFIXES)
        and p in canvas_by_uri
    ]
    ignored = [
        p
        for p in all_files
        if p.startswith(SCREEN_PREFIXES)
        and p.endswith(HTML_SUFFIX)
        and p not in canvas_by_uri
    ]
    screens = []
    for uri in screen_files:
        node = canvas_by_uri[uri]
        width = node.get("width") or 1280
        node_height = node.get("height") or 1024
        screens.append(
            {
                "sourceUri": uri,
                "title": node.get("title") or uri,
                "etag": node.get("etag"),
                "width": width,
                "height": VIEWPORT_RENDER_HEIGHTS.get(width, node_height),
                "canvasNode": True,
            }
        )
    print(
        f"screen files to render: {len(screens)} "
        f"({len(ignored)} non-canvas VFS files ignored)"
    )
    if only:
        screens = [s for s in screens if only in str(s.get("sourceUri", ""))]
        print(f"--only {only!r}: {len(screens)} screens to render")
    skipped_prefix = [p for p in all_files if p.startswith(DOWNLOAD_SKIP_PREFIXES)]
    if skipped_prefix:
        print(
            f"download-skip prefixes {DOWNLOAD_SKIP_PREFIXES}: "
            f"{len(skipped_prefix)} VFS files not mirrored"
        )
    download_paths = [
        p
        for p in all_files
        if p not in ignored and not p.startswith(DOWNLOAD_SKIP_PREFIXES)
    ]
    return screens, download_paths, set(canvas_by_uri)


def load_manifest(manifest_path: Path) -> dict:
    if not manifest_path.exists():
        return {}
    try:
        parsed = json.loads(manifest_path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    # Valid JSON of the wrong shape heals like a missing manifest (the
    # next sync rewrites it), it must not crash main() with AttributeError.
    if not isinstance(parsed, dict):
        return {}
    screens = parsed.get("screens", {})
    return screens if isinstance(screens, dict) else {}


def load_raw_manifest(manifest_path: Path) -> dict | None:
    """Whole on-disk manifest (projectId/syncedAt/screens), or None."""
    if not manifest_path.exists():
        return None
    try:
        raw = json.loads(manifest_path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None
    return raw if isinstance(raw, dict) else None


def finalize_sync(
    out_dir: Path,
    new_manifest: dict,
    old_raw: dict | None,
    project_id: str,
    rendered: int,
    failed: list,
    synced_at: str | None = None,
) -> tuple[bool, str]:
    """Write manifest.json + INDEX.md, unless the run changed nothing.

    No-op (foilcap#2626) iff: no failures, nothing rendered, the candidate
    screens equal the RAW (pre-prune) old manifest screens, the old
    top-level projectId matches this run's project, and INDEX.md on disk
    byte-equals the text rendered from the raw old manifest. Anything
    else (missing/stale files, project change, canvas deletion) falls
    back to today's unconditional write with a fresh syncedAt.
    Returns (written, applied_synced_at).
    """
    manifest_path = out_dir / "manifest.json"
    index_path = out_dir / "INDEX.md"
    old_screens = old_raw.get("screens") if isinstance(old_raw, dict) else None
    is_noop = False
    if (
        not failed
        and rendered == 0
        and isinstance(old_screens, dict)
        and old_raw.get("projectId") == project_id
        and new_manifest == old_screens
        and manifest_path.exists()
        and index_path.exists()
    ):
        try:
            expected_index = render_index(
                out_dir,
                old_raw.get("projectId", ""),
                old_raw.get("syncedAt", ""),
                old_screens,
            )
            is_noop = index_path.read_text(encoding="utf-8") == expected_index
        except (OSError, ValueError, AttributeError, TypeError):
            is_noop = False
    if is_noop:
        applied = str(old_raw.get("syncedAt", ""))
        print(
            "no-op: screen set, htmlSha256 and project unchanged; "
            f"manifest.json/INDEX.md not rewritten "
            f"(syncedAt={applied} and previous etags preserved)"
        )
        return False, applied
    applied = synced_at or datetime.now(timezone.utc).isoformat()
    manifest = {
        "projectId": project_id,
        "syncedAt": applied,
        "screens": new_manifest,
    }
    manifest_path.parent.mkdir(parents=True, exist_ok=True)
    manifest_path.write_text(
        json.dumps(manifest, ensure_ascii=False, indent=1) + "\n", encoding="utf-8"
    )
    write_index(out_dir, project_id, applied, new_manifest)
    return True, applied


def prune_manifest(old_manifest: dict, canvas_uris: set[str]) -> dict:
    """Entries for screens outside this run survive (--only), orphans do not."""
    return {
        uri: entry
        for uri, entry in old_manifest.items()
        if not (uri.endswith(HTML_SUFFIX) and uri not in canvas_uris)
    }


def build_jobs(
    screens: list[dict],
    out_dir: Path,
    old_manifest: dict,
    new_manifest: dict,
    force: bool,
    no_render: bool,
):
    """Manifest entries for this run's screens + render jobs for changed ones."""
    jobs: list[tuple[str, Path, Path, int, int]] = []
    skipped = 0
    for node in screens:
        uri = node["sourceUri"]
        html_path = safe_join(out_dir, uri)
        png_path = html_path.with_suffix(".png")
        digest = (
            hashlib.sha256(html_path.read_bytes()).hexdigest()
            if html_path.exists()
            else ""
        )
        width = int(node.get("width") or 1280)
        height = int(node.get("height") or 1024)
        old_entry = old_manifest.get(uri, {})
        # foilcap#2626: unchanged HTML keeps the previous etag (Stitch
        # hands out fresh node etags even when the HTML is identical);
        # changed/new screens take the fresh node etag.
        carry_etag = (
            old_entry.get("etag")
            if digest and old_entry.get("htmlSha256") == digest
            else None
        )
        new_manifest[uri] = {
            "sourceUri": uri,
            "title": node.get("title"),
            "etag": carry_etag or node.get("etag"),
            "width": width,
            "height": height,
            "html": uri,
            "png": str(png_path.relative_to(out_dir)) if not no_render else None,
            "htmlSha256": digest,
            "canvasNode": bool(node.get("canvasNode")),
        }
        if no_render:
            continue
        unchanged = (
            not force
            and png_path.exists()
            and old_manifest.get(uri, {}).get("htmlSha256") == digest
        )
        if unchanged:
            skipped += 1
            print(f"skip (unchanged) {uri}")
            continue
        jobs.append((uri, html_path, png_path, width, height))
    return jobs, skipped


def run_jobs(chromium_binary: str, jobs: list[tuple[str, Path, Path, int, int]]):
    """Render all jobs sequentially in ONE Chromium process (shared HTTP cache)."""
    rendered = 0
    failed: list[tuple[str, str]] = []
    try:
        with ChromiumCDP(chromium_binary) as browser:
            for uri, html_path, png_path, width, height in jobs:
                try:
                    browser.render(html_path, png_path, width, height)
                    rendered += 1
                    print(f"rendered {uri} -> {png_path}")
                except Exception as exc:
                    failed.append((uri, str(exc)[:160]))
                    print(f"FAIL {uri}: {exc}", file=sys.stderr)
    except Exception as exc:
        failed_uris = {u for u, _ in failed}
        for uri, *_ in jobs:
            if uri not in failed_uris:
                failed.append((uri, f"browser start failed: {exc}"[:160]))
        print(f"FAIL chromium launch: {exc}", file=sys.stderr)
    return rendered, failed


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--project",
        default=os.environ.get("STITCH_PROJECT_ID", DEFAULT_PROJECT_ID),
        help="Stitch project ID (default: origa)",
    )
    parser.add_argument(
        "--out", default="design", help="output directory (default: design)"
    )
    parser.add_argument(
        "--dry-run", action="store_true", help="list plan, write nothing"
    )
    parser.add_argument(
        "--force", action="store_true", help="re-render even if HTML unchanged"
    )
    parser.add_argument("--no-render", action="store_true", help="download HTML only")
    parser.add_argument(
        "--only", default="", help="render only screens whose path contains SUBSTR"
    )
    parser.add_argument("--chromium", default=None, help="path to chromium binary")
    args = parser.parse_args()

    out_dir = Path(args.out)
    mcp = Mcp(api_key())

    screens, download_paths, canvas_uris = collect_plan(mcp, args.project, args.only)

    if args.dry_run:
        for path in download_paths:
            print(f"  would download {path}")
        for node in screens:
            uri = node["sourceUri"]
            print(f"  would render {uri} -> {Path(uri).with_suffix('.png')}")
        return 0

    download_files(mcp, args.project, download_paths, out_dir)
    print(f"downloaded {len(download_paths)} VFS files into {out_dir}/")

    manifest_path = out_dir / "manifest.json"
    old_manifest = load_manifest(manifest_path)
    old_raw = load_raw_manifest(manifest_path)
    new_manifest = prune_manifest(old_manifest, canvas_uris)
    jobs, skipped = build_jobs(
        screens, out_dir, old_manifest, new_manifest, args.force, args.no_render
    )
    rendered, failed = 0, []
    if jobs:
        rendered, failed = run_jobs(find_chromium(args.chromium), jobs)

    _written, _synced_at = finalize_sync(
        out_dir, new_manifest, old_raw, args.project, rendered, failed
    )
    index_path = out_dir / "INDEX.md"

    print(
        f"done: rendered={rendered} skipped={skipped} failed={len(failed)} "
        f"manifest={manifest_path} index={index_path}"
    )
    for uri, why in failed:
        print(f"  FAILED {uri}: {why}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
