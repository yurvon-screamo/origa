"""Regression tests for the format_map ↔ pattern anchor guard.

The guard exists because the v2→v3 content migration rewrote the
丁寧語 rule into ～ます／～です but kept the v2-era anchor
VerbToOKudasai (honorific お～ください), so the grammar quiz presented
お開きください as the correct "polite ます/です" construction and the
tokenizer mislabeled honorific forms. These tests pin the guard's
behavior contract: which chains must pass, which must fail, and which
are skipped as unjudgeable.

Unit tests exercise ``check_rule_format_map`` as a black box over minimal
rule dicts (the function only reads rule_id, content.pattern and
format_map). One integration test pins the schema-gate wiring through
``validate_corpus``.
"""

from __future__ import annotations

import json

import pytest

from _cdn_corpus import corpus_dir
from _format_map_check import check_rule_format_map
from _grammar_pattern_substrings import pattern_substrings
from grammar_corpus_validation import validate_corpus
from grammar_rule_validation import REQUIRED_LANGS
from grammar_validation_report import Report


def _rule(rule_id: str, pattern: str, format_map: dict | None) -> dict:
    """Minimal rule shaped the way check_rule_format_map reads it."""
    rule: dict = {
        "rule_id": rule_id,
        "level": "N4",
        "content": {"English": {"pattern": pattern}},
    }
    if format_map is not None:
        rule["format_map"] = format_map
    return rule


def _check(rule: dict) -> Report:
    report = Report()
    check_rule_format_map(rule, report)
    return report


def _full_rule(rule_id: str, pattern: str, format_map: dict | None) -> dict:
    """Rule that also passes every structural check of validate_corpus
    (all four v3 locales, so the only possible error source is the anchor
    guard — structural locale errors must not mask it)."""
    content = {
        "title": pattern,
        "short_description": f"test rule {rule_id}",
        "explanation": "explanation body",
        "how_to_form": "| a | b |\n|---|---|\n| c | d |",
        "examples": "```\n例文\n```",
        "pro_tip": "",
        "nuances": {"common_mistakes": [], "notes": [{"tag": "other", "text": "note"}]},
        "pattern": pattern,
    }
    rule: dict = {
        "rule_id": rule_id,
        "level": "N4",
        "content": {lang: dict(content) for lang in REQUIRED_LANGS},
    }
    if format_map is not None:
        rule["format_map"] = format_map
    return rule


# ---------------------------------------------------------------------------
# matching chains pass
# ---------------------------------------------------------------------------


def test_addpostfix_matching_pattern_tail_passes():
    report = _check(
        _rule(
            "01AAAAAAAAAAAAAAAAAAAAAAAAAA",
            "～てください",
            {"Verb": [{"VerbToTeForm": {}}, {"AddPostfix": {"postfix": "ください"}}]},
        )
    )
    assert report.errors == []


def test_conjugation_matching_pattern_tail_passes():
    report = _check(
        _rule("01AAAAAAAAAAAAAAAAAAAAAAAAAB", "～ます", {"Verb": [{"VerbToMasu": {}}]})
    )
    assert report.errors == []


def test_optionality_markers_stripped_from_pattern():
    report = _check(
        _rule(
            "01AAAAAAAAAAAAAAAAAAAAAAAAAC",
            "～（さ）せてもらえませんか",
            {
                "Verb": [
                    {"VerbToCausative": {}},
                    {"VerbToTeForm": {}},
                    {"AddPostfix": {"postfix": "もらえませんか"}},
                ]
            },
        )
    )
    assert report.errors == []


def test_bracket_qualifiers_stripped_from_pattern():
    report = _check(
        _rule(
            "01AAAAAAAAAAAAAAAAAAAAAAAAAD",
            "～ため[に]",
            {"Verb": [{"AddPostfix": {"postfix": "ため"}}]},
        )
    )
    assert report.errors == []


def test_kanji_postfix_matches_kanji_pattern_run():
    report = _check(
        _rule(
            "01AAAAAAAAAAAAAAAAAAAAAAAAAE",
            "～た結果",
            {"Verb": [{"VerbToTa": {}}, {"AddPostfix": {"postfix": "結果"}}]},
        )
    )
    assert report.errors == []


def test_known_good_entry_passes_without_pattern_overlap():
    report = _check(
        _rule("01G000000000000000KR000000", "～ておく", {"Verb": [{"VerbToToku": {}}]})
    )
    assert report.errors == []


# ---------------------------------------------------------------------------
# mismatching chains fail
# ---------------------------------------------------------------------------


def test_wrong_action_family_fails():
    """The pinned incident: polite ます／です pattern with an honorific
    お～ください anchor (the migrated 丁寧語 rule)."""
    report = _check(
        _rule(
            "01G000000000000000ZW000000",
            "～ます／～です",
            {"Verb": [{"VerbToOKudasai": {}}]},
        )
    )
    assert len(report.errors) == 1
    assert "ください" in report.errors[0]
    assert "～ます／～です" in report.errors[0]


def test_any_failing_pos_chain_fails_the_rule():
    format_map = {
        "Verb": [{"VerbToMasu": {}}],
        "NaAdjective": [{"AddPostfix": {"postfix": "限定削除"}}],
    }
    report = _check(_rule("01AAAAAAAAAAAAAAAAAAAAAAAAAF", "～ます／～です", format_map))
    assert len(report.errors) == 1
    assert "/format_map/NaAdjective" in report.errors[0]


# ---------------------------------------------------------------------------
# skip rules: chains and patterns the heuristic must not judge
# ---------------------------------------------------------------------------


def test_single_kana_chain_is_skipped_silently():
    report = _check(
        _rule(
            "01AAAAAAAAAAAAAAAAAAAAAAAAAG", "～おかげだ", {"Verb": [{"VerbToTa": {}}]}
        )
    )
    assert report.errors == []
    assert report.warnings == []  # た is a known 1-kana signature, not table rot


def test_pattern_without_two_char_kana_is_skipped():
    report = _check(
        _rule(
            "01AAAAAAAAAAAAAAAAAAAAAAAAAH",
            "～（よ）う",
            {"Verb": [{"VerbToVolitional": {}}]},
        )
    )
    assert report.errors == []


def test_action_consumed_by_later_replacepostfix_is_ignored():
    format_map = {
        "Verb": [
            {"VerbToNai": {}},
            {
                "ReplacePostfix": {
                    "old_postfix": "ない",
                    "new_postfix": "なければなりません",
                }
            },
        ]
    }
    report = _check(
        _rule("01AAAAAAAAAAAAAAAAAAAAAAAAAI", "～なければなりません", format_map)
    )
    assert report.errors == []


# ---------------------------------------------------------------------------
# table rot detection
# ---------------------------------------------------------------------------


def test_action_missing_from_signature_table_warns():
    report = _check(
        _rule(
            "01AAAAAAAAAAAAAAAAAAAAAAAAAJ",
            "～ます",
            {"Verb": [{"VerbToFutureTense": {}}]},
        )
    )
    assert report.errors == []
    assert len(report.warnings) == 1
    assert "VerbToFutureTense" in report.warnings[0]


def test_malformed_postfix_payload_is_an_error_not_table_rot():
    report = _check(
        _rule(
            "01AAAAAAAAAAAAAAAAAAAAAAAAAK",
            "～ます",
            {"Verb": [{"AddPostfix": {}}]},
        )
    )
    assert len(report.errors) == 1
    assert "missing string 'postfix'" in report.errors[0]
    assert report.warnings == []


# ---------------------------------------------------------------------------
# integration: schema gate + real corpus
# ---------------------------------------------------------------------------


def test_schema_other_than_three_is_rejected(tmp_path, monkeypatch, capsys):
    """The validator is v3-only: the legacy v2 corpus is retired, so any
    other schema marker is a corpus error (the old two-lang v2 mode is
    gone with it)."""
    from validate_grammar_v3 import main

    corpus = tmp_path / "grammar.json"
    data = {
        "schema": 2,
        "grammar": [_full_rule("01G000000000000000ZW000000", "～ます／～です", None)],
    }
    corpus.write_text(json.dumps(data), encoding="utf-8")
    monkeypatch.setattr("sys.argv", ["validate_grammar_v3.py", str(corpus)])

    exit_code = main()

    assert exit_code == 1
    assert any(
        "schema marker must be 3" in line
        for line in capsys.readouterr().out.splitlines()
    )


def test_anchor_check_runs_on_the_v3_corpus():
    format_map = {"Verb": [{"VerbToOKudasai": {}}]}
    data = {
        "schema": 3,
        "grammar": [
            _full_rule("01G000000000000000ZW000000", "～ます／～です", format_map)
        ],
    }
    report = Report()
    validate_corpus(data, report, REQUIRED_LANGS, check_anchors=True)
    anchor_errors = [e for e in report.errors if "share no kana run" in e]
    # The anchor guard — not structural validation — decides the outcome.
    assert anchor_errors
    assert len(report.errors) == len(anchor_errors)


def test_shipped_v3_corpus_has_no_anchor_errors():
    """Positive corpus-wide proof: the deployed corpus passes the anchor guard.

    A missing corpus is a failure, not a skip: the resolver follows ADR-083
    and CI unpacks the corpus artifact into the same directory, so a green
    result must mean the guard actually ran.
    """
    corpus = corpus_dir() / "grammar" / "grammar_v3.json"
    if not corpus.exists():
        pytest.fail(
            f"shipped v3 grammar corpus not found at {corpus} — set $ORIGA_CDN_DIR "
            "or seed ~/origa-cdn (AGENTS.md -> 'Local corpus'); CI unpacks the "
            "cdn-data artifact before this test"
        )
    data = json.loads(corpus.read_text(encoding="utf-8").lstrip("﻿"))
    report = Report()
    validate_corpus(data, report, REQUIRED_LANGS, check_anchors=True)
    assert report.errors == []


def test_pattern_substrings_handles_optionality_and_alternatives():
    assert pattern_substrings("～（よ）う") == set()
    assert "ため" in pattern_substrings("～ため[に]")
    assert "ましょう" in pattern_substrings("～ましょう／～よう")


# ---------------------------------------------------------------------------
# bold lead glued to following text by a single newline (uwuwu#2589, #2585)
# ---------------------------------------------------------------------------

_BOLD_LEAD_RULE_ID = "01G000000000000000ZW000000"


def _bold_lead_report(value: object, field: str = "explanation") -> Report:
    rule = _full_rule(_BOLD_LEAD_RULE_ID, "～ます", None)
    rule["content"]["English"][field] = value
    report = Report()
    validate_corpus(
        {"schema": 3, "grammar": [rule]}, report, REQUIRED_LANGS, check_anchors=False
    )
    return report


def _bold_lead_errors(value: object, field: str = "explanation") -> list[str]:
    report = _bold_lead_report(value, field)
    return [e for e in report.errors if "bold lead" in e]


@pytest.mark.parametrize(
    "explanation",
    [
        "**Лиды**\nтекст",
        "текст\n\n**Лиды**\nтекст",
        "# Заголовок\n**Лиды**\nтекст",
        "**Лиды:**\nтекст",
        "**Лиды**\r\nтекст",
        "**Лиды**\n   текст",
        "  **Лиды**\nтекст",
    ],
)
def test_glued_bold_lead_in_explanation_is_an_error(explanation):
    report = _bold_lead_report(explanation)

    assert len(report.errors) == 1
    assert "bold lead" in report.errors[0]
    assert f"ERROR {_BOLD_LEAD_RULE_ID}/English:" in report.errors[0]


def test_two_glued_bold_leads_are_two_errors():
    errors = _bold_lead_errors("**Первый**\nодин\n\n**Второй**\nдва")

    assert len(errors) == 2
    assert "Первый" in errors[0]
    assert "Второй" in errors[1]


@pytest.mark.parametrize(
    "explanation",
    [
        "**Лиды**\n\nтекст",
        "**Лиды**\n   \nтекст",
        "**Лиды**\n",
        "**Лиды**",
        "**Лиды**: текст",
        "**Лиды:** текст",
        "текст **Лиды** в середине строки",
        "**   **\nтекст",
    ],
)
def test_separated_or_run_in_bold_lead_is_clean(explanation):
    assert _bold_lead_errors(explanation) == []


def test_glued_bold_lead_outside_explanation_is_clean():
    """The guard covers `explanation` only (NFT-1 of #2585): bold labels in
    other fields, e.g. `examples`, are legitimate structure."""
    assert _bold_lead_errors("**Лиды**\nтекст", field="pro_tip") == []


def test_non_string_explanation_skips_bold_lead_guard():
    report = _bold_lead_report(None)

    assert [e for e in report.errors if "bold lead" in e] == []
    assert any("missing/non-string field 'explanation'" in e for e in report.errors)
