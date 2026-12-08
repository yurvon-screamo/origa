"""Evaluate the boolean part of a GitHub Actions expression after substitution."""

from __future__ import annotations

import ast


def eval_bool(expression: str) -> bool:
    tree = ast.parse(expression, mode="eval")

    def visit(node: ast.AST) -> bool:
        if isinstance(node, ast.Expression):
            return visit(node.body)
        if isinstance(node, ast.Constant):
            return bool(node.value)
        if isinstance(node, ast.BoolOp):
            values = [visit(value) for value in node.values]
            return all(values) if isinstance(node.op, ast.And) else any(values)
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.Not):
            return not visit(node.operand)
        raise AssertionError(f"unsupported expression node: {node!r}")

    return visit(tree)
