"""Tools for AI agents: definitions to send and a function to call.

``parse_amount`` reads one amount, ``find_amounts`` the amounts in a text, and ``check_text`` says
which figures of a text its sources have. The header is an argument because an agent reading a
table knows it, and a number without its header is how a figure ends up 1000 times too small.
"""

from __future__ import annotations

import json
from collections.abc import Mapping
from typing import Any

from . import _core

__all__ = ["NAME", "ToolInputError", "definition", "definitions", "output_schema", "call", "run"]

NAME = "parse_amount"


class ToolInputError(ValueError):
    """The call was malformed; the message says how to fix it."""


def definition() -> dict[str, Any]:
    """The tool ``parse_amount``, as the Anthropic API takes it. The parameters are plain JSON
    Schema."""
    return definitions()[0]


def definitions() -> list[dict[str, Any]]:
    """All three tools, ``parse_amount`` first."""
    tools: list[dict[str, Any]] = json.loads(_core.tool_definitions())
    return tools


def output_schema(name: str = NAME) -> dict[str, Any]:
    """What a tool answers, as JSON Schema."""
    schema = _core.tool_output_schema(name)
    if schema is None:
        raise ToolInputError(f"unknown tool {name!r}")
    answer: dict[str, Any] = json.loads(schema)
    return answer


OUTPUT_SCHEMA: dict[str, Any] = output_schema()


def call(arguments: Mapping[str, Any]) -> dict[str, Any]:
    """Run ``parse_amount``. Values come back as strings, because JSON numbers lose digits."""
    return run(NAME, arguments)


def run(name: str, arguments: Mapping[str, Any]) -> dict[str, Any]:
    """Run one of the tools, as :func:`call` does."""
    # Every argument is text, or a list of texts. Of anything else the core says so, as it does of
    # a number.
    given: dict[str, Any] | int = 0
    if isinstance(arguments, Mapping):
        given = {str(key): _plain(value) for key, value in arguments.items()}
    done, answer = _core.tool_run(name, json.dumps(given, ensure_ascii=False))
    if not done:
        raise ToolInputError(answer)
    result: dict[str, Any] = json.loads(answer)
    return result


def _plain(value: object) -> str | list[str | int] | int | None:
    if value is None or isinstance(value, str):
        return value
    if isinstance(value, list | tuple):
        return [item if isinstance(item, str) else 0 for item in value]
    return 0
