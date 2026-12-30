"""One tool for AI agents: a definition to send and a function to call.

The header is an argument because an agent reading a table knows it, and a number without its
header is how a figure ends up 1000 times too small.
"""

from __future__ import annotations

import json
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


def call(arguments: dict[str, Any]) -> dict[str, Any]:
    """Run the tool. Values come back as strings, because JSON numbers lose digits."""
    # Anything that JSON does not have is a wrong argument, which the core says of a number too.
    done, answer = _core.tool_call(json.dumps(arguments, default=lambda _: 0))
    if not done:
        raise ToolInputError(answer)
    result: dict[str, Any] = json.loads(answer)
    return result
