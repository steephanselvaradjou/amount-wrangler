"""``amount-wrangler-mcp``: the tools over MCP, for Claude Desktop, Claude Code, Cursor and any
other MCP client.

A transport and nothing more: every call goes to :mod:`amount_wrangler.tool`, so this server
and a direct tool call cannot disagree.

Needs the optional MCP SDK: ``pip install "amount-wrangler[mcp]"``. Without it the command
says so and exits.
"""

from __future__ import annotations

import json
import sys
from typing import Any

from . import __version__, tool

try:
    import anyio
    import mcp.types as types
    from mcp.server import Server, ServerRequestContext
    from mcp.server.stdio import stdio_server
    from mcp.shared.exceptions import MCPError
except ImportError as exc:
    _SDK = False
    # Not installed, or installed and broken (a missing pywintypes, say): telling someone
    # with the extra installed to install it hides the real fault, so the two differ.
    if exc.name in ("mcp", "anyio"):
        _INSTALL = 'amount-wrangler-mcp needs the MCP SDK: pip install "amount-wrangler[mcp]"'
    else:
        _INSTALL = f"amount-wrangler-mcp could not load the MCP SDK: {exc}"
else:
    _SDK = True
    _INSTALL = ""

_TITLES = {
    "parse_amount": "Read an amount",
    "find_amounts": "Find the amounts in a text",
    "check_text": "Check the figures in a text",
}
_INSTRUCTIONS = (
    "Call parse_amount to turn a written amount into its exact value instead of converting "
    "millions, crores or a table's units yourself. For a table cell, pass the header and the row "
    "label too. Call find_amounts for the amounts in a longer text. Before you give the user a "
    "text with figures that you wrote from data, call check_text with those figures as its "
    "sources. Tell the user about any notes that come back, and never fill in a value that was "
    "refused."
)


def build_server() -> Server[Any]:
    """The server, unstarted: ``amount-wrangler-mcp`` runs it over stdio, and tests connect
    to it in-process."""
    if not _SDK:
        raise ImportError(_INSTALL)
    return Server(
        "amount-wrangler",
        version=__version__,
        title="amount-wrangler",
        description="Reads written business amounts as exact values.",
        instructions=_INSTRUCTIONS,
        on_list_tools=_list_tools,
        on_call_tool=_call_tool,
    )


async def _list_tools(
    ctx: ServerRequestContext[Any], params: types.PaginatedRequestParams | None
) -> types.ListToolsResult:
    return types.ListToolsResult(
        tools=[
            types.Tool(
                name=spec["name"],
                title=_TITLES[spec["name"]],
                description=spec["description"],
                input_schema=spec["input_schema"],
                output_schema=tool.output_schema(spec["name"]),
                # It reads text and computes; nothing outside the call changes.
                annotations=types.ToolAnnotations(
                    read_only_hint=True,
                    destructive_hint=False,
                    idempotent_hint=True,
                    open_world_hint=False,
                ),
            )
            for spec in tool.definitions()
        ]
    )


async def _call_tool(
    ctx: ServerRequestContext[Any], params: types.CallToolRequestParams
) -> types.CallToolResult:
    if params.name not in _TITLES:
        # A protocol error, as MCP asks for a tool the server does not have: the client
        # asked for something that is not there, and no model can fix that by retrying.
        raise MCPError(
            code=types.INVALID_PARAMS,
            message=f"unknown tool {params.name!r}; this server has {', '.join(_TITLES)}",
        )
    try:
        answer = tool.run(params.name, params.arguments or {})
    except tool.ToolInputError as exc:
        # An error result, not a protocol error, as MCP asks for arguments that fail
        # validation: the model reads it and fixes the call.
        return _error(str(exc))
    except Exception as exc:  # a fault in the library, not in the call
        # Still a result, as MCP asks of a tool that fails while running, so the model can
        # say what happened; the server carries on for the next call.
        return _error(f"amount-wrangler failed on this input: {type(exc).__name__}: {exc}")
    # The answer twice, as MCP asks of structured results: as data for clients that read
    # structured content, and as its JSON text for those that only show text -- compact,
    # since it is a copy and a long text's answer is large.
    return types.CallToolResult(
        content=[types.TextContent(text=json.dumps(answer, separators=(",", ":")))],
        structured_content=answer,
    )


def _error(message: str) -> types.CallToolResult:
    return types.CallToolResult(content=[types.TextContent(text=message)], is_error=True)


async def _serve() -> None:
    server = build_server()
    async with stdio_server() as (read, write):
        await server.run(read, write, server.create_initialization_options())


def main() -> int:
    if not _SDK:
        print(_INSTALL, file=sys.stderr)
        return 1
    try:
        anyio.run(_serve)
    except KeyboardInterrupt:  # Ctrl+C when run by hand at a terminal: no traceback
        return 130
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
