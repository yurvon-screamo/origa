"""Ported from foilcap design/tests (itself ported from uwuwu-agent
design/tests, uwuwu#2459) with the origa adaptations
(DOWNLOAD_SKIP_PREFIXES documentation/ and bdd/ exclusions), plus the
foilcap#2626 no-op finalize / etag-carry cases. Any canvas-node .html
(any prefix) is a screen; criterion is the canvas node in canvas_list
(#2394), not the path prefix.

FakeMcp stubs the external Stitch MCP transport; everything else is real.
Run: uv run --project scripts pytest scripts/tests/test_sync_stitch_design.py
"""

import copy
import hashlib
import json
import tempfile
import unittest
from pathlib import Path

import sync_stitch_design as sync


class FakeMcp:
    """Stitch MCP stand: canvas_list + recursive file_list over a fixed tree."""

    NODES = [
        {
            "sourceUri": "html/CompactChat190.html",
            "title": "Compact190",
            "etag": "e1",
            "width": 190,
            "height": 400,
        },
        {
            "sourceUri": "screens/Y/index.html",
            "title": "Y",
            "etag": "e2",
            "width": 1280,
            "height": 800,
        },
        {
            "sourceUri": "components/Z.html",
            "title": "Znode",
            "etag": "e3",
            "width": 300,
            "height": 100,
        },
        {
            "sourceUri": "newprefix/Gen.html",
            "title": "Gen",
            "etag": "e4",
            "width": 640,
            "height": 480,
        },
        {"sourceUri": "docs/README.md", "title": "doc", "etag": "e5"},
        {"sourceUri": "images/pic.png", "title": "img", "etag": "e6"},
        {"sourceUri": "html/NoVfs.html", "title": "NoVfs", "etag": "e7"},
        {"sourceUri": "documentation/Guide.html", "title": "Guide", "etag": "e8"},
        {"sourceUri": "bdd/Guide.html", "title": "BddGuide", "etag": "e9"},
        "not-a-dict",
        {"title": "no-uri"},
    ]
    TREE = {
        "": [
            ("html", True),
            ("screens", True),
            ("components", True),
            ("newprefix", True),
            ("docs", True),
            ("images", True),
            ("other", True),
            ("documentation", True),
            ("bdd", True),
            ("tailwind.config.js", False),
        ],
        "html": [("html/CompactChat190.html", False), ("html/old-variant.html", False)],
        "screens": [("screens/Y", True), ("screens/Old", True)],
        "screens/Y": [("screens/Y/index.html", False)],
        "screens/Old": [("screens/Old/index.html", False)],
        "components": [("components/Footer.html", False), ("components/Z.html", False)],
        "newprefix": [("newprefix/Gen.html", False)],
        "docs": [("docs/README.md", False)],
        "images": [("images/pic.png", False)],
        "other": [("other/Thing.html", False), ("other/readme.md", False)],
        "documentation": [("documentation/Guide.html", False)],
        "bdd": [("bdd/Guide.html", False), ("bdd/features/auth.feature", False)],
    }

    def call(self, method, args):
        if method == "canvas_list":
            return {"nodes": self.NODES}
        if method == "file_list":
            directory = args.get("directoryPath", "")
            return {
                "fileEntries": [
                    {"path": path, "isDirectory": is_dir}
                    for path, is_dir in self.TREE.get(directory, [])
                ]
            }
        raise AssertionError(f"unexpected MCP method {method}")


def collect(only=""):
    return sync.collect_plan(FakeMcp(), "project", only)


def screen_uris(screens):
    return [s["sourceUri"] for s in screens]


class CollectPlanCanvasCriterionTest(unittest.TestCase):
    def test_html_node_is_rendered(self):
        # Arrange / Act
        screens, _downloads, _canvas = collect()
        # Assert: html/CompactChat190.html (foilcap#2404 incident shape)
        self.assertIn("html/CompactChat190.html", screen_uris(screens))

    def test_screens_node_still_rendered(self):
        screens, _downloads, _canvas = collect()
        self.assertIn("screens/Y/index.html", screen_uris(screens))

    def test_node_with_unseen_prefix_is_rendered(self):
        screens, _downloads, _canvas = collect()
        self.assertIn("newprefix/Gen.html", screen_uris(screens))

    def test_components_node_is_rendered(self):
        screens, _downloads, _canvas = collect()
        self.assertIn("components/Z.html", screen_uris(screens))

    def test_canvas_node_metadata_reaches_screen(self):
        screens, _downloads, _canvas = collect()
        self.assertIn("html/CompactChat190.html", screen_uris(screens))
        screen = next(
            s for s in screens if s["sourceUri"] == "html/CompactChat190.html"
        )
        self.assertEqual(screen["width"], 190)
        self.assertEqual(screen["etag"], "e1")

    def test_non_html_nodes_are_not_screens(self):
        screens, _downloads, canvas_uris = collect()
        self.assertNotIn("docs/README.md", screen_uris(screens))
        self.assertNotIn("images/pic.png", screen_uris(screens))
        self.assertNotIn("docs/README.md", canvas_uris)

    def test_documentation_node_is_not_a_screen(self):
        # origa adaptation: documentation/** is our own uploaded contour
        # (end2end/documentation).
        screens, _downloads, canvas_uris = collect()
        self.assertNotIn("documentation/Guide.html", screen_uris(screens))
        self.assertNotIn("documentation/Guide.html", canvas_uris)

    def test_documentation_vfs_file_is_not_downloaded(self):
        _screens, downloads, _canvas = collect()
        self.assertNotIn("documentation/Guide.html", downloads)

    def test_bdd_node_is_not_a_screen(self):
        # origa adaptation: bdd/** is our own uploaded Gherkin suite
        # (end2end/bdd/features).
        screens, _downloads, canvas_uris = collect()
        self.assertNotIn("bdd/Guide.html", screen_uris(screens))
        self.assertNotIn("bdd/Guide.html", canvas_uris)

    def test_bdd_vfs_file_is_not_downloaded(self):
        _screens, downloads, _canvas = collect()
        self.assertNotIn("bdd/Guide.html", downloads)
        self.assertNotIn("bdd/features/auth.feature", downloads)

    def test_node_without_vfs_file_is_not_rendered(self):
        # Pre-existing behaviour, named NOTICED in the task plan.
        screens, _downloads, canvas_uris = collect()
        self.assertNotIn("html/NoVfs.html", screen_uris(screens))
        self.assertIn("html/NoVfs.html", canvas_uris)


class CollectPlanIgnoredAndMirroredTest(unittest.TestCase):
    def test_non_canvas_html_under_html_is_ignored_and_not_downloaded(self):
        screens, downloads, _canvas = collect()
        self.assertNotIn("html/old-variant.html", screen_uris(screens))
        self.assertNotIn("html/old-variant.html", downloads)

    def test_non_canvas_html_under_screens_is_ignored_and_not_downloaded(self):
        screens, downloads, _canvas = collect()
        self.assertNotIn("screens/Old/index.html", screen_uris(screens))
        self.assertNotIn("screens/Old/index.html", downloads)

    def test_non_canvas_components_html_is_mirrored_not_rendered(self):
        screens, downloads, _canvas = collect()
        self.assertIn("components/Footer.html", downloads)
        self.assertNotIn("components/Footer.html", screen_uris(screens))

    def test_non_canvas_html_outside_screen_prefixes_is_mirrored(self):
        screens, downloads, _canvas = collect()
        self.assertIn("other/Thing.html", downloads)
        self.assertNotIn("other/Thing.html", screen_uris(screens))

    def test_non_html_files_are_mirrored(self):
        _screens, downloads, _canvas = collect()
        self.assertIn("tailwind.config.js", downloads)
        self.assertIn("docs/README.md", downloads)


class OnlyFilterTest(unittest.TestCase):
    def test_only_filters_screens_but_keeps_full_canvas_set(self):
        screens, _downloads, canvas_uris = collect(only="CompactChat")
        self.assertEqual(screen_uris(screens), ["html/CompactChat190.html"])
        self.assertIn("screens/Y/index.html", canvas_uris)


class PruneManifestTest(unittest.TestCase):
    OLD = {
        "html/CompactChat190.html": {"x": 1},
        "html/Orphan.html": {"x": 2},
        "screens/Old/index.html": {"x": 3},
        "components/Gone.html": {"x": 4},
        "newprefix/Gone.html": {"x": 5},
        "tailwind.config.js": {"x": 6},
        "docs/README.md": {"x": 7},
    }

    def prune(self, only=""):
        _screens, _downloads, canvas_uris = collect(only=only)
        return sync.prune_manifest(dict(self.OLD), canvas_uris)

    def test_html_orphan_is_pruned(self):
        self.assertNotIn("html/Orphan.html", self.prune())

    def test_screens_orphan_is_pruned(self):
        self.assertNotIn("screens/Old/index.html", self.prune())

    def test_any_prefix_html_orphan_is_pruned(self):
        pruned = self.prune()
        self.assertNotIn("components/Gone.html", pruned)
        self.assertNotIn("newprefix/Gone.html", pruned)

    def test_canvas_entries_survive_prune(self):
        self.assertIn("html/CompactChat190.html", self.prune())

    def test_non_html_entries_survive_prune(self):
        pruned = self.prune()
        self.assertIn("tailwind.config.js", pruned)
        self.assertIn("docs/README.md", pruned)

    def test_only_run_prune_keeps_other_canvas_entries(self):
        _screens, _downloads, canvas_uris = collect(only="CompactChat")
        pruned = sync.prune_manifest(
            {**dict(self.OLD), "screens/Y/index.html": {"x": 8}}, canvas_uris
        )
        self.assertIn("screens/Y/index.html", pruned)
        self.assertNotIn("html/Orphan.html", pruned)


class BuildJobsTest(unittest.TestCase):
    def test_html_screen_png_sits_next_to_html_and_unchanged_is_skipped(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            html = out / "html" / "CompactChat190.html"
            html.parent.mkdir(parents=True)
            html.write_text("<html>compact</html>", encoding="utf-8")
            png = out / "html" / "CompactChat190.png"
            png.write_bytes(b"\x89PNG")
            screens = [
                {
                    "sourceUri": "html/CompactChat190.html",
                    "title": "Compact190",
                    "etag": "e1",
                    "width": 190,
                    "height": 400,
                    "canvasNode": True,
                }
            ]
            old = {
                "html/CompactChat190.html": {
                    "htmlSha256": sync.hashlib.sha256(html.read_bytes()).hexdigest()
                }
            }
            new_manifest = {}

            jobs, skipped = sync.build_jobs(
                screens, out, old, new_manifest, force=False, no_render=False
            )

            self.assertEqual(jobs, [])
            self.assertEqual(skipped, 1)
            entry = new_manifest["html/CompactChat190.html"]
            self.assertEqual(entry["png"], "html/CompactChat190.png")

    def test_changed_html_screen_yields_one_render_job_next_to_html(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            html = out / "html" / "CompactChat190.html"
            html.parent.mkdir(parents=True)
            html.write_text("<html>compact v2</html>", encoding="utf-8")
            screens = [
                {
                    "sourceUri": "html/CompactChat190.html",
                    "title": "Compact190",
                    "etag": "e1",
                    "width": 190,
                    "height": 400,
                    "canvasNode": True,
                }
            ]
            # Old sha is stale and no PNG exists yet: the screen changed.
            old = {"html/CompactChat190.html": {"htmlSha256": "stale"}}
            new_manifest = {}

            jobs, skipped = sync.build_jobs(
                screens, out, old, new_manifest, force=False, no_render=False
            )

            self.assertEqual(skipped, 0)
            self.assertEqual(len(jobs), 1)
            uri, html_path, png_path, width, height = jobs[0]
            self.assertEqual(uri, "html/CompactChat190.html")
            self.assertEqual(html_path, html)
            self.assertEqual(png_path, out / "html" / "CompactChat190.png")
            self.assertEqual((width, height), (190, 400))
            entry = new_manifest["html/CompactChat190.html"]
            self.assertEqual(entry["png"], "html/CompactChat190.png")
            self.assertEqual(
                entry["htmlSha256"], sync.hashlib.sha256(html.read_bytes()).hexdigest()
            )

    def test_unchanged_html_carries_previous_etag(self):
        # foilcap#2626 NFT-1: Stitch hands out fresh node etags for unchanged
        # HTML; the manifest entry must keep the previous etag.
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            html = out / "html" / "A.html"
            html.parent.mkdir(parents=True)
            html.write_text("<html>a</html>", encoding="utf-8")
            (out / "html" / "A.png").write_bytes(b"\x89PNG")
            screens = [
                {
                    "sourceUri": "html/A.html",
                    "title": "A",
                    "etag": "fresh-node-etag",
                    "width": 10,
                    "height": 20,
                    "canvasNode": True,
                }
            ]
            old = {
                "html/A.html": {
                    "htmlSha256": hashlib.sha256(html.read_bytes()).hexdigest(),
                    "etag": "previous-etag",
                }
            }
            new_manifest = {}
            sync.build_jobs(
                screens, out, old, new_manifest, force=False, no_render=False
            )
            self.assertEqual(new_manifest["html/A.html"]["etag"], "previous-etag")

    def test_changed_html_gets_fresh_node_etag(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            html = out / "html" / "A.html"
            html.parent.mkdir(parents=True)
            html.write_text("<html>v2</html>", encoding="utf-8")
            (out / "html" / "A.png").write_bytes(b"\x89PNG")
            screens = [
                {
                    "sourceUri": "html/A.html",
                    "title": "A",
                    "etag": "fresh-node-etag",
                    "width": 10,
                    "height": 20,
                    "canvasNode": True,
                }
            ]
            old = {"html/A.html": {"htmlSha256": "stale", "etag": "previous-etag"}}
            new_manifest = {}
            sync.build_jobs(
                screens, out, old, new_manifest, force=False, no_render=False
            )
            self.assertEqual(new_manifest["html/A.html"]["etag"], "fresh-node-etag")


class LoadManifestShapeTest(unittest.TestCase):
    """Review Low (foilcap#2626 round 2): valid JSON of the wrong shape
    must heal like a missing manifest, not crash main() before
    load_raw_manifest even runs."""

    def load(self, tmp, text):
        path = Path(tmp) / "manifest.json"
        path.write_text(text, encoding="utf-8")
        return sync.load_manifest(path)

    def test_list_json_heals_to_empty(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(self.load(tmp, "[1, 2]"), {})

    def test_string_json_heals_to_empty(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(self.load(tmp, '"oops"'), {})

    def test_screens_list_heals_to_empty(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(self.load(tmp, '{"screens": [1]}'), {})

    def test_normal_manifest_still_loads_screens(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(
                self.load(tmp, '{"screens": {"a": {"x": 1}}}'), {"a": {"x": 1}}
            )

    def test_index_header_does_not_promise_every_run(self):
        text = sync.render_index(Path("."), "p", "t", {})
        self.assertNotIn("при каждом запуске", text)
        self.assertIn("при содержательном изменении синка", text)


PROJECT = "12041964276445551044"
OLD_SYNC = "2026-12-15T13:02:05+00:00"
NEW_SYNC = "2026-12-16T00:00:00+00:00"


def make_entry(uri, title, etag, png="html/x.png"):
    return {
        "sourceUri": uri,
        "title": title,
        "etag": etag,
        "width": 10,
        "height": 20,
        "html": uri,
        "png": png,
        "htmlSha256": "sha-" + uri,
        "canvasNode": True,
    }


class FinalizeSyncTest(unittest.TestCase):
    """foilcap#2626: finalize path (decision + write + log), hermetic."""

    def seed(self, out):
        (out / "html").mkdir(parents=True, exist_ok=True)
        screens = {
            "html/A.html": make_entry("html/A.html", "A", "old-a", "html/A.png"),
            "html/B.html": make_entry("html/B.html", "B", "old-b", "html/B.png"),
        }
        (out / "html" / "A.html").write_text("<html>a</html>", encoding="utf-8")
        (out / "html" / "B.html").write_text("<html>b</html>", encoding="utf-8")
        (out / "html" / "A.png").write_bytes(b"\x89PNG")
        (out / "html" / "B.png").write_bytes(b"\x89PNG")
        raw = {"projectId": PROJECT, "syncedAt": OLD_SYNC, "screens": screens}
        (out / "manifest.json").write_text(
            json.dumps(raw, ensure_ascii=False, indent=1) + "\n", encoding="utf-8"
        )
        sync.write_index(out, PROJECT, OLD_SYNC, screens)
        return raw, screens

    def finalize(
        self,
        out,
        candidate,
        raw,
        project=PROJECT,
        rendered=0,
        failed=None,
        synced_at=NEW_SYNC,
    ):
        return sync.finalize_sync(
            out, candidate, raw, project, rendered, failed or [], synced_at=synced_at
        )

    def test_a_unchanged_run_is_noop_and_bytes_untouched(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            raw, screens = self.seed(out)
            before_m = (out / "manifest.json").read_bytes()
            before_i = (out / "INDEX.md").read_bytes()

            written, applied = self.finalize(out, copy.deepcopy(screens), raw)

            self.assertFalse(written)
            self.assertEqual(applied, OLD_SYNC)
            self.assertEqual((out / "manifest.json").read_bytes(), before_m)
            self.assertEqual((out / "INDEX.md").read_bytes(), before_i)

    def test_a_force_rendered_writes_even_when_candidate_equal(self):
        # --force consequence of the predicate: rendered > 0 forbids no-op.
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            raw, screens = self.seed(out)
            written, applied = self.finalize(
                out, copy.deepcopy(screens), raw, rendered=1
            )
            self.assertTrue(written)
            self.assertEqual(applied, NEW_SYNC)

    def test_b_mixed_run_fresh_etag_only_for_changed_screen(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            raw, screens = self.seed(out)
            # Align old shas with the seeded files, B changed on disk.
            for uri in screens:
                p = out / uri
                screens[uri]["htmlSha256"] = hashlib.sha256(p.read_bytes()).hexdigest()
            (out / "html" / "B.html").write_text("<html>b v2</html>", encoding="utf-8")
            raw = {"projectId": PROJECT, "syncedAt": OLD_SYNC, "screens": screens}
            (out / "manifest.json").write_text(
                json.dumps(raw, ensure_ascii=False, indent=1) + "\n", encoding="utf-8"
            )
            nodes = [
                {
                    "sourceUri": "html/A.html",
                    "title": "A",
                    "etag": "fresh-a",
                    "width": 10,
                    "height": 20,
                    "canvasNode": True,
                },
                {
                    "sourceUri": "html/B.html",
                    "title": "B",
                    "etag": "fresh-b",
                    "width": 10,
                    "height": 20,
                    "canvasNode": True,
                },
            ]
            candidate = {}
            jobs, _skipped = sync.build_jobs(
                nodes, out, screens, candidate, force=False, no_render=False
            )
            self.assertEqual(len(jobs), 1)  # only B re-renders

            written, applied = self.finalize(
                candidate=candidate, out=out, raw=raw, rendered=len(jobs)
            )

            self.assertTrue(written)
            self.assertEqual(applied, NEW_SYNC)
            self.assertEqual(candidate["html/A.html"]["etag"], "old-a")
            self.assertEqual(candidate["html/B.html"]["etag"], "fresh-b")
            on_disk = json.loads((out / "manifest.json").read_text(encoding="utf-8"))
            self.assertEqual(on_disk["syncedAt"], NEW_SYNC)
            self.assertEqual(on_disk["screens"]["html/A.html"]["etag"], "old-a")

    def test_b_no_render_png_none_differs_and_writes(self):
        # --no-render consequence: candidate png=None != previous path.
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            raw, screens = self.seed(out)
            candidate = copy.deepcopy(screens)
            candidate["html/A.html"]["png"] = None
            written, _applied = self.finalize(out, candidate, raw)
            self.assertTrue(written)

    def test_c_screen_deleted_from_canvas_is_not_noop(self):
        # Guard on raw (pre-prune) comparison: candidate without B differs.
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            raw, screens = self.seed(out)
            candidate = {"html/A.html": copy.deepcopy(screens["html/A.html"])}
            written, _applied = self.finalize(out, candidate, raw)
            self.assertTrue(written)
            on_disk = json.loads((out / "manifest.json").read_text(encoding="utf-8"))
            self.assertNotIn("html/B.html", on_disk["screens"])

    def test_d_other_project_is_not_noop(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            raw, screens = self.seed(out)
            written, _applied = self.finalize(
                out, copy.deepcopy(screens), raw, project="999"
            )
            self.assertTrue(written)
            on_disk = json.loads((out / "manifest.json").read_text(encoding="utf-8"))
            self.assertEqual(on_disk["projectId"], "999")

    def test_e_stale_index_is_not_noop_and_heals(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            raw, screens = self.seed(out)
            with open(out / "INDEX.md", "a", encoding="utf-8") as fh:
                fh.write("\nSTALE-MARKER\n")
            written, _applied = self.finalize(out, copy.deepcopy(screens), raw)
            self.assertTrue(written)
            self.assertNotIn(
                "STALE-MARKER", (out / "INDEX.md").read_text(encoding="utf-8")
            )

    def test_g_failed_run_is_not_noop(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            raw, screens = self.seed(out)
            written, _applied = self.finalize(
                out, copy.deepcopy(screens), raw, failed=[("html/A.html", "boom")]
            )
            self.assertTrue(written)


class FinalizeBoundaryTest(unittest.TestCase):
    """Tester pins (foilcap#2626): plan edges not covered by the dev suite —
    missing INDEX/manifest, --only subset, metadata-only change, missing
    PNG, wrong-shape raw manifest. Same finalize path as main()."""

    def seed(self, out):
        (out / "html").mkdir(parents=True, exist_ok=True)
        screens = {
            "html/A.html": make_entry("html/A.html", "A", "old-a", "html/A.png"),
            "html/B.html": make_entry("html/B.html", "B", "old-b", "html/B.png"),
        }
        (out / "html" / "A.html").write_text("<html>a</html>", encoding="utf-8")
        (out / "html" / "B.html").write_text("<html>b</html>", encoding="utf-8")
        (out / "html" / "A.png").write_bytes(b"\x89PNG")
        (out / "html" / "B.png").write_bytes(b"\x89PNG")
        for uri in screens:
            screens[uri]["htmlSha256"] = hashlib.sha256(
                (out / uri).read_bytes()
            ).hexdigest()
        raw = {"projectId": PROJECT, "syncedAt": OLD_SYNC, "screens": screens}
        (out / "manifest.json").write_text(
            json.dumps(raw, ensure_ascii=False, indent=1) + "\n", encoding="utf-8"
        )
        sync.write_index(out, PROJECT, OLD_SYNC, screens)
        return raw, screens

    def finalize(self, out, candidate, raw):
        return sync.finalize_sync(
            out, candidate, raw, PROJECT, 0, [], synced_at=NEW_SYNC
        )

    def test_missing_index_is_not_noop_and_recreates_it(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            raw, screens = self.seed(out)
            (out / "INDEX.md").unlink()

            written, applied = self.finalize(out, copy.deepcopy(screens), raw)

            self.assertTrue(written)
            self.assertEqual(applied, NEW_SYNC)
            self.assertTrue((out / "INDEX.md").exists())

    def test_missing_manifest_raw_none_is_not_noop_and_writes(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            _raw, screens = self.seed(out)
            (out / "manifest.json").unlink()
            raw_none = sync.load_raw_manifest(out / "manifest.json")
            self.assertIsNone(raw_none)

            written, applied = self.finalize(out, copy.deepcopy(screens), raw_none)

            self.assertTrue(written)
            self.assertEqual(applied, NEW_SYNC)
            on_disk = json.loads((out / "manifest.json").read_text(encoding="utf-8"))
            self.assertEqual(on_disk["syncedAt"], NEW_SYNC)

    def test_only_subset_unchanged_is_noop(self):
        # --only path as in main(): prune seeds the candidate, build_jobs
        # rebuilds only the subset entry (unchanged -> carried etag).
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            raw, screens = self.seed(out)
            before_m = (out / "manifest.json").read_bytes()
            before_i = (out / "INDEX.md").read_bytes()
            candidate = sync.prune_manifest(screens, {"html/A.html", "html/B.html"})
            nodes = [
                {
                    "sourceUri": "html/A.html",
                    "title": "A",
                    "etag": "fresh-a",
                    "width": 10,
                    "height": 20,
                    "canvasNode": True,
                }
            ]

            jobs, skipped = sync.build_jobs(
                nodes, out, screens, candidate, force=False, no_render=False
            )
            self.assertEqual((jobs, skipped), ([], 1))

            written, applied = self.finalize(out, candidate, raw)

            self.assertFalse(written)
            self.assertEqual(applied, OLD_SYNC)
            self.assertEqual((out / "manifest.json").read_bytes(), before_m)
            self.assertEqual((out / "INDEX.md").read_bytes(), before_i)

    def test_metadata_only_change_writes_but_carries_etag(self):
        # Same htmlSha256, renamed title: entries differ -> write, but the
        # etag is still carried by sha equality.
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            raw, screens = self.seed(out)
            candidate = sync.prune_manifest(screens, {"html/A.html", "html/B.html"})
            nodes = [
                {
                    "sourceUri": "html/A.html",
                    "title": "A-renamed",
                    "etag": "fresh-a",
                    "width": 10,
                    "height": 20,
                    "canvasNode": True,
                }
            ]
            sync.build_jobs(
                nodes, out, screens, candidate, force=False, no_render=False
            )

            written, _applied = self.finalize(out, candidate, raw)

            self.assertTrue(written)
            on_disk = json.loads((out / "manifest.json").read_text(encoding="utf-8"))
            self.assertEqual(on_disk["screens"]["html/A.html"]["title"], "A-renamed")
            self.assertEqual(on_disk["screens"]["html/A.html"]["etag"], "old-a")

    def test_missing_png_same_sha_renders_but_carries_etag(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            html = out / "html" / "A.html"
            html.parent.mkdir(parents=True)
            html.write_text("<html>a</html>", encoding="utf-8")
            screens = [
                {
                    "sourceUri": "html/A.html",
                    "title": "A",
                    "etag": "fresh-a",
                    "width": 10,
                    "height": 20,
                    "canvasNode": True,
                }
            ]
            old = {
                "html/A.html": {
                    "htmlSha256": hashlib.sha256(html.read_bytes()).hexdigest(),
                    "etag": "previous-etag",
                }
            }
            new_manifest = {}

            jobs, skipped = sync.build_jobs(
                screens, out, old, new_manifest, force=False, no_render=False
            )

            self.assertEqual(skipped, 0)
            self.assertEqual(len(jobs), 1)  # PNG absent -> must render
            self.assertEqual(new_manifest["html/A.html"]["etag"], "previous-etag")

    def test_wrong_shape_raw_manifest_is_not_noop_and_does_not_crash(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            _raw, screens = self.seed(out)
            bad_path = out / "manifest.json"
            bad_path.write_text("[1, 2]", encoding="utf-8")
            self.assertIsNone(sync.load_raw_manifest(bad_path))
            screens_list_raw = {
                "projectId": PROJECT,
                "syncedAt": OLD_SYNC,
                "screens": [1, 2],
            }

            written, applied = self.finalize(
                out, copy.deepcopy(screens), screens_list_raw
            )

            self.assertTrue(written)
            self.assertEqual(applied, NEW_SYNC)


class ViewportHeightTest(unittest.TestCase):
    """Origa adaptation: render at e2e viewport heights (1280x800, 390x844)."""

    def test_desktop_and_mobile_nodes_render_at_e2e_viewport_dimensions(self):
        nodes = [
            {
                "sourceUri": "screens/home/Home.html",
                "title": "Home",
                "width": 1280,
                "height": 1024,
                "etag": "e1",
            },
            {
                "sourceUri": "screens/home/HomeMobile.html",
                "title": "HomeMobile",
                "width": 390,
                "height": 1106,
                "etag": "e2",
            },
        ]

        class McpStub:
            def call(self, method, args):
                if method == "canvas_list":
                    return {"nodes": nodes}
                if method == "file_list":
                    if args.get("directoryPath", "") == "":
                        return {
                            "fileEntries": [
                                {"path": n["sourceUri"], "isDirectory": False}
                                for n in nodes
                            ]
                        }
                    return {"fileEntries": []}
                raise AssertionError(method)

        screens, _downloads, _canvas = sync.collect_plan(McpStub(), "p", "")
        self.assertEqual(
            [(s["width"], s["height"]) for s in screens],
            [(1280, 800), (390, 844)],
        )


if __name__ == "__main__":
    unittest.main()
