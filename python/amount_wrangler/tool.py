"""One tool for AI agents: a definition to send and a function to call.

The header is an argument because an agent reading a table knows it, and a number without its
header is how a figure ends up 1000 times too small.
"""

from __future__ import annotations

import json
from collections.abc import Mapping
from typing import Any

from . import _core

__all__ = ["NAME", "ToolInputError", "definition", "call"]

NAME = "parse_amount"
OUTPUT_SCHEMA: dict[str, Any] = json.loads(_core.tool_output_schema())


class ToolInputError(ValueError):
    """The call was malformed; the message says how to fix it."""


def definition() -> dict[str, Any]:
    """The tool, as the Anthropic API takes it. The parameters are plain JSON Schema."""
    tool: dict[str, Any] = json.loads(_core.tool_definition())
    return tool


def call(arguments: Mapping[str, Any]) -> dict[str, Any]:
    """Run the tool. Values come back as strings, because JSON numbers lose digits."""
    # Every argument is text. Of anything else the core says so, as it does of a number.
    given: dict[str, Any] | int = 0
    if isinstance(arguments, Mapping):
        given = {
            str(name): value if value is None or isinstance(value, str) else 0
            for name, value in arguments.items()
        }
    done, answer = _core.tool_call(json.dumps(given, ensure_ascii=False))
    if not done:
        raise ToolInputError(answer)
    result: dict[str, Any] = json.loads(answer)
    return result
