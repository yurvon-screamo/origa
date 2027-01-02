"""Tests for scripts/audit_color_roles.py (issue #2033).

Two layers per the approved plan:

- CI layer: pure-python classifier unit tests on synthetic histograms.
  Always run in the python-tests job (no system packages there).
- Frame binding: sha256 of the two probe frames against the pin, pure
  python, runs in CI on every capture PR.
- Integration layer: golden probe frames through the real ImageMagick
  histogram. Skipped when neither magick nor convert is installed;
  CI intentionally does not run it, local runs verify the golden numbers.
"""

from __future__ import annotations

import hashlib
import shutil
from pathlib import Path

import pytest

import audit_color_roles as audit
import color_role_metric as metric
import frame_histogram as histogram

REPO_ROOT = Path(__file__).resolve().parents[2]
PROBE_DIR = (
    REPO_ROOT / "end2end" / "documentation" / "features" / "lesson" / "screenshots"
)
PROBE_DESKTOP = (
    PROBE_DIR / "acquaintance-counter-slide--counter-presentation--desktop--ru-RU.png"
)
PROBE_MOBILE = (
    PROBE_DIR / "acquaintance-counter-slide--counter-presentation--mobile--ru-RU.png"
)
TOOL = shutil.which("magick") or shutil.which("convert")


def rgb(hexv: str) -> tuple[int, int, int]:
    return tuple(int(hexv[i : i + 2], 16) for i in (1, 3, 5))


def test_classify_synthetic_shares_and_no_flags():
    entries = [
        (rgb("#fdfbf7"), 6000),  # bg-paper, dominant exact
        (rgb("#f7f4ee"), 3000),  # bg-cream, secondary exact
        (rgb("#3d4535"), 500),  # accent-olive exact
        (rgb("#1a1915"), 500),  # fg-black exact
    ]
    m = metric.classify_histogram(entries)
    assert m["total_pixels"] == 10000
    assert m["role_pct"]["dominant"] == pytest.approx(60.0)
    assert m["role_pct"]["secondary"] == pytest.approx(30.0)
    assert m["role_pct"]["accent"] == pytest.approx(5.0)
    assert m["role_pct"]["dark"] == pytest.approx(5.0)
    assert m["surfaces_pct"] == pytest.approx(90.0)
    assert m["paper_within_surfaces_pct"] == pytest.approx(66.6667, abs=0.001)
    assert m["secondary_within_surfaces_pct"] == pytest.approx(33.3333, abs=0.001)
    assert m["exact_pct"] == pytest.approx(100.0)
    assert m["delta3_pct"] == pytest.approx(100.0)
    assert m["accent_exact_share_of_accent"] == pytest.approx(100.0)
    assert m["flags"] == []


def test_flag_v1_accent_over_ten_percent():
    entries = [(rgb("#fdfbf7"), 8000), (rgb("#a65d3f"), 2000)]
    m = metric.classify_histogram(entries)
    assert m["role_pct"]["accent"] == pytest.approx(20.0)
    assert "V1" in m["flags"]


def test_flags_v2_v3_secondary_dominates_surfaces():
    entries = [(rgb("#fdfbf7"), 3000), (rgb("#ede8dd"), 7000)]
    m = metric.classify_histogram(entries)
    assert m["paper_within_surfaces_pct"] == pytest.approx(30.0)
    assert "V2" in m["flags"]
    assert "V3" in m["flags"]


def test_flag_v4_two_coequal_accents():
    entries = [
        (rgb("#fdfbf7"), 9400),
        (rgb("#3d4535"), 300),  # olive 3%
        (rgb("#a65d3f"), 300),  # terracotta 3%, ratio 1.0 < 2
    ]
    m = metric.classify_histogram(entries)
    assert "V4" in m["flags"]


def test_no_v4_when_one_accent_dominates():
    entries = [
        (rgb("#fdfbf7"), 9400),
        (rgb("#3d4535"), 400),  # olive 4%
        (rgb("#a65d3f"), 200),  # terracotta 2%, ratio 2.0 not < 2
    ]
    m = metric.classify_histogram(entries)
    assert "V4" not in m["flags"]


def test_low_confidence_when_far_from_palette():
    entries = [(rgb("#0000ff"), 9000), (rgb("#fdfbf7"), 1000)]
    m = metric.classify_histogram(entries)
    assert m["delta3_pct"] == pytest.approx(10.0)
    assert "LOW_CONFIDENCE" in m["flags"]


def test_antialiased_accent_is_not_exact():
    # One step away from accent-olive (#3d4535): within delta<=3 of the
    # token (classified as accent) but not an exact fill.
    near_olive = (62, 70, 54)
    entries = [(rgb("#fdfbf7"), 9000), (near_olive, 1000)]
    m = metric.classify_histogram(entries)
    assert m["role_pct"]["accent"] == pytest.approx(10.0)
    assert m["exact_role_pct"]["accent"] == pytest.approx(0.0)
    assert m["delta3_pct"] == pytest.approx(100.0)
    assert m["accent_exact_share_of_accent"] == pytest.approx(0.0)


def test_parse_histogram_output_lines():
    text = (
        "         18452: (26,25,21) #1A1915 srgb(26,25,21)\n"
        "            60: (27,26,22) #1B1A16 srgb(27,26,22)\n"
        "some other line\n"
    )
    entries = histogram.parse_histogram_output(text)
    assert entries == [((26, 25, 21), 18452), ((27, 26, 22), 60)]


def _frame(
    viewport: str, accent: float, paper_within: float, full_page=False, flags=()
):
    return {
        "viewport": viewport,
        "fullPage": full_page,
        "flags": list(flags),
        "role_pct": {"accent": accent},
        "paper_within_surfaces_pct": paper_within,
    }


def test_aggregate_excludes_fullpage_and_low_confidence():
    frames = [
        _frame("desktop", 1.0, 90.0),
        _frame("desktop", 3.0, 70.0),
        _frame("desktop", 50.0, 10.0, full_page=True),  # excluded: fullPage
        _frame("desktop", 60.0, 5.0, flags=["LOW_CONFIDENCE"]),  # excluded
        _frame("mobile", 2.0, 80.0),
    ]
    agg = metric.aggregate(frames)
    assert agg["frames_included"] == 3
    assert agg["desktop"]["frames"] == 2
    assert agg["desktop"]["median_accent_pct"] == pytest.approx(2.0)
    assert agg["mobile"]["median_accent_pct"] == pytest.approx(2.0)


# The golden numbers are bound to the exact bytes of the probe frames: a
# recapture changes the picture, and the shares drift with it. The pins were
# measured on the frames of commit eb09186dd (recaptured 2026-12-22,
# uwuwu#2865), remeasured on the recapture of 2027-01-02 (uwuwu#2886
# batch) with ImageMagick 7.1.2-39 through
# `histogram.histogram_entries` (`magick <png> -format %c histogram:info:`).
# A recapture of a probe frame goes red on purpose: remeasure and repin in
# the same PR.
PROBE_SHA256 = {
    PROBE_DESKTOP: "e1909a51b2113550ab455937d05bd422f9b46c70050e9d8022ff874e7de95def",
    PROBE_MOBILE: "efdf7804720aaccb507e686921c1118cd524c4a8076cc34f728e00c61e3f6729",
}

# png, surfaces_pct, accent role %, exact %, delta<=3 %
GOLDEN_PROBE_PINS = [
    (PROBE_DESKTOP, 96.9719, 0.1659, 78.3242, 83.3788),
    (PROBE_MOBILE, 95.0055, 0.5146, 79.6011, 84.2815),
]


def assert_probe_frame_pinned(png: Path) -> None:
    """Frame bytes must match the pin the golden numbers were measured on."""
    assert png.exists(), f"probe frame missing from the checkout: {png.name}"
    digest = hashlib.sha256(png.read_bytes()).hexdigest()
    assert digest == PROBE_SHA256[png], (
        f"{png.name}: probe frames were recaptured, repin the numbers "
        f"(sha256 {digest[:12]}, pinned {PROBE_SHA256[png][:12]})"
    )


@pytest.mark.parametrize("png", [PROBE_DESKTOP, PROBE_MOBILE])
def test_probe_frames_match_pinned_bytes(png):
    # Pure python, so CI runs it on every capture PR without ImageMagick.
    assert_probe_frame_pinned(png)


@pytest.mark.skipif(TOOL is None, reason="neither magick nor convert installed")
@pytest.mark.parametrize("png, surfaces, accent, exact, delta3", GOLDEN_PROBE_PINS)
def test_golden_probe_frames(png, surfaces, accent, exact, delta3):
    assert_probe_frame_pinned(png)
    metrics = metric.classify_histogram(histogram.histogram_entries(png, TOOL))
    assert metrics["surfaces_pct"] == pytest.approx(surfaces, abs=0.2)
    assert metrics["role_pct"]["accent"] == pytest.approx(accent, abs=0.2)
    assert metrics["exact_pct"] == pytest.approx(exact, abs=0.2)
    assert metrics["delta3_pct"] == pytest.approx(delta3, abs=0.2)


def test_flag_boundaries_are_pinned():
    # V1 is strict: accent exactly 10% of frame does not fire.
    m = metric.classify_histogram([(rgb("#fdfbf7"), 9000), (rgb("#a65d3f"), 1000)])
    assert m["role_pct"]["accent"] == pytest.approx(10.0)
    assert "V1" not in m["flags"]
    # V2 is strict: paper exactly 60% within surfaces does not fire.
    m = metric.classify_histogram([(rgb("#fdfbf7"), 6000), (rgb("#f7f4ee"), 4000)])
    assert m["paper_within_surfaces_pct"] == pytest.approx(60.0)
    assert "V2" not in m["flags"]
    # V3 is inclusive: secondary exactly equal to paper fires.
    m = metric.classify_histogram([(rgb("#fdfbf7"), 5000), (rgb("#f7f4ee"), 5000)])
    assert m["secondary_within_surfaces_pct"] == pytest.approx(
        m["paper_within_surfaces_pct"]
    )
    assert "V3" in m["flags"]


def test_build_report_refuses_missing_doc_dir(tmp_path):
    with pytest.raises(SystemExit, match="not found"):
        audit.build_report(tmp_path / "nope", "magick")


def test_build_report_refuses_empty_doc_dir(tmp_path):
    (tmp_path / "features").mkdir()
    with pytest.raises(SystemExit, match="empty"):
        audit.build_report(tmp_path, "magick")


def test_palette_tokens_match_input_css():
    # The classifier set is a closed copy of origa_ui/input.css; a palette
    # drift there must fail here instead of silently auditing stale colors.
    # The check is symmetric: the hex definitions in CSS (minus the two
    # documented duplicates below) must equal the TOKENS names, so both a
    # token dropped from TOKENS and a token added to CSS go red.
    import re

    css = (REPO_ROOT / "origa_ui" / "input.css").read_text(encoding="utf-8")
    css_hex = {
        name.lower(): hexv.lower()
        for name, hexv in re.findall(r"--([\w-]+):\s*(#[0-9a-fA-F]{6})\b", css)
    }
    # Documented duplicates, not classifier tokens: border-dark repeats
    # fg-black (#1a1915), token-highlight-active repeats token-highlight.
    for duplicate in ("border-dark", "token-highlight-active"):
        css_hex.pop(duplicate, None)
    token_hex = {name: hexv.lower() for name, hexv, _role in metric.TOKENS}
    assert css_hex == token_hex


def test_flag_v4_second_accent_boundary():
    # Second accent exactly 2% fires when the ratio is below 2.
    m = metric.classify_histogram(
        [
            (rgb("#fdfbf7"), 9600),
            (rgb("#3d4535"), 200),  # olive 2%
            (rgb("#a65d3f"), 200),  # terracotta 2%, ratio 1.0
        ]
    )
    assert "V4" in m["flags"]
    # Second accent just below 2% does not fire, however coequal it looks.
    m = metric.classify_histogram(
        [
            (rgb("#fdfbf7"), 9602),
            (rgb("#3d4535"), 200),
            (rgb("#a65d3f"), 198),
        ]
    )
    assert "V4" not in m["flags"]


def test_low_confidence_boundary_at_seventy_percent():
    # delta<=3 share exactly at the 70% threshold is still confident.
    m = metric.classify_histogram([(rgb("#fdfbf7"), 7000), (rgb("#0000ff"), 3000)])
    assert m["delta3_pct"] == pytest.approx(70.0)
    assert "LOW_CONFIDENCE" not in m["flags"]


def test_classify_refuses_empty_histogram():
    with pytest.raises(ValueError, match="empty histogram"):
        metric.classify_histogram([])


def test_parse_histogram_comma_counts():
    entries = histogram.parse_histogram_output(
        "   1,024,000: (253,251,247) #FDFBF7 srgb(253,251,247)\n"
    )
    assert entries == [((253, 251, 247), 1024000)]


def test_find_tool_refuses_silently_missing_imagemagick(monkeypatch):
    monkeypatch.setattr(histogram.shutil, "which", lambda _name: None)
    with pytest.raises(SystemExit, match="ImageMagick not found"):
        histogram.find_tool()


def _doc_tree(tmp_path: Path, frame_name: str) -> Path:
    doc = tmp_path / "documentation"
    shots = tmp_path / "shots"
    shots.mkdir(parents=True)
    (shots / "viewports.ts").write_text(
        "export const VIEWPORTS = {\n"
        '  desktop: { tag: "desktop", width: 1280, height: 800 },\n'
        '  mobile: { tag: "mobile", width: 390, height: 844 },\n'
        '  "mobile-short": { tag: "mobile-short", width: 390, height: 400 },\n'
        "};\n",
        encoding="utf-8",
    )
    (doc / "features" / "home" / "screenshots").mkdir(parents=True)
    (doc / "features" / "home" / "screenshots" / frame_name).write_bytes(b"x")
    (doc / "inventory.toml").write_text(
        '[[scenarios]]\nid = "home"\ntitle = "Главный экран"\n'
        'route = "/home"\nlocale = "ru-RU"\npreset = "fresh"\nfeature = "home"\n',
        encoding="utf-8",
    )
    return doc


def test_build_report_refuses_malformed_frame_name(tmp_path):
    doc = _doc_tree(tmp_path, "broken.png")
    with pytest.raises(SystemExit, match="malformed frame name"):
        audit.build_report(doc, "magick")


def test_build_report_refuses_unknown_viewport(tmp_path):
    doc = _doc_tree(tmp_path, "home--home--phablet--ru-RU.png")
    with pytest.raises(SystemExit, match="unknown viewport"):
        audit.build_report(doc, "magick")


def test_build_report_refuses_unknown_scenario(tmp_path):
    doc = _doc_tree(tmp_path, "ghost--home--desktop--ru-RU.png")
    with pytest.raises(SystemExit, match="not in inventory"):
        audit.build_report(doc, "magick")


def test_scenario_routes_do_not_borrow_state_route_for_routeless_last_scenario(
    tmp_path,
):
    # The last [[scenarios]] block runs into [[states]] in the file; a
    # routeless scenario there must stay routeless instead of borrowing
    # the first state's route line (Low fix round, uwuwu#1844).
    doc = tmp_path / "documentation"
    doc.mkdir()
    (doc / "inventory.toml").write_text(
        '[[scenarios]]\nid = "home"\nroute = "/home"\n'
        '[[scenarios]]\nid = "routeless"\ntitle = "Без маршрута"\n'
        '[[states]]\nid = "page:home"\nroute = "/state-route"\n',
        encoding="utf-8",
    )
    assert audit._scenario_routes(doc) == {"home": "/home", "routeless": ""}
