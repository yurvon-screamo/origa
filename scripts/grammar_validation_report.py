"""The findings sink of the grammar v3 validator.

One Report per validation run: errors block, warnings do not. The
`ERROR <where>: ...` / `WARN  <where>: ...` line shape is the CLI
output contract, so it lives in exactly one place.
"""

from __future__ import annotations


class Report:
    def __init__(self) -> None:
        self.errors: list[str] = []
        self.warnings: list[str] = []

    def error(self, where: str, message: str) -> None:
        self.errors.append(f"ERROR {where}: {message}")

    def warn(self, where: str, message: str) -> None:
        self.warnings.append(f"WARN  {where}: {message}")
