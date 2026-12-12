"""uwuwu#2266: pin the Russian word-form table in the Irodori generator.

``russian_word_form`` in ``scripts/generate_irodori_sets.py`` duplicates the
declension table of the Rust ``counted_phrase`` (origa_ui i18n). The Rust
side is covered by unit tests; this module pins the Python side against the
same vectors so a drift in either implementation surfaces here instead of
in shipped set descriptions.

The generator imports openpyxl at module level, which is not a dependency
of the pytest job, so the test lifts only the ``russian_word_form``
function out of the shipped source AST and executes it in a minimal
namespace — the same approach as ``test_counter_audio_key``.
"""

from __future__ import annotations

import ast
from pathlib import Path

_REPO_ROOT = Path(__file__).resolve().parents[2]
_GENERATOR = _REPO_ROOT / "scripts" / "generate_irodori_sets.py"


def _load_russian_word_form():
    tree = ast.parse(_GENERATOR.read_text(encoding="utf-8"))
    for node in tree.body:
        if isinstance(node, ast.FunctionDef) and node.name == "russian_word_form":
            module = ast.Module(body=[node], type_ignores=[])
            namespace: dict = {}
            exec(compile(module, str(_GENERATOR), "exec"), namespace)
            return namespace["russian_word_form"]
    raise AssertionError("russian_word_form not found in generate_irodori_sets.py")


russian_word_form = _load_russian_word_form()

# Same vectors as the Rust counted_phrase tests (i18n.rs).
CASES = [
    (0, "слов"),
    (1, "слово"),
    (2, "слова"),
    (3, "слова"),
    (4, "слова"),
    (5, "слов"),
    (11, "слов"),
    (12, "слов"),
    (14, "слов"),
    (21, "слово"),
    (22, "слова"),
    (25, "слов"),
    (101, "слово"),
    (111, "слов"),
    (112, "слов"),
    (121, "слово"),
    (122, "слова"),
    (664, "слова"),
]


def test_russian_word_form_matches_declension_table() -> None:
    for count, expected in CASES:
        assert russian_word_form(count) == expected, f"count={count}"
