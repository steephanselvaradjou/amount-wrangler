"""Formatting, the command line, the agent tool and the MCP server."""

import builtins
import json
import subprocess
import sys

import pytest

import amount_wrangler
from amount_wrangler import Amount, format_amount, parse_amount, tool
from amount_wrangler.__main__ import main


@pytest.mark.parametrize(("text", "style", "want"), [
    ("₹5.2 Cr", "indian", "₹5.2 Cr"), ("₹5.2 Cr", "international", "₹52 million"),
    ("₹80 lakh", "indian", "₹80 lakh"), ("₹1.5 lakh crore", "indian", "₹1.5 lakh Cr"),
    ("₹1.5 lakh crore", "international", "₹1.5 trillion"), ("₹99,999", "indian", "₹99,999"),
    ("US$1,234.50", None, "US$1,234.50"), ("$2.5B", None, "$2.5 billion"),
    ("Rs 5 lakh", "indian", "Rs 5 lakh"), ("SGD 5m", None, "SGD 5 million"),
    ("(₹1,200)", None, "-₹1,200"), ("~₹5 Cr", None, "~₹5 Cr"), ("12.5%", None, "12.5%"),
    ("₹5-6 lakh", None, "₹5 lakh to ₹6 lakh"), ("₹12,345.25 crore", None, "₹12,345.25 crore"),
    ("₹90 lakh - 1.2 Cr", None, "₹90 lakh to ₹120 lakh"),
    ("₹500 to ₹50,000", None, "₹500 to ₹50,000"), ("KWD 1.2340", None, "KWD 1.2340"),
])
def test_format(text, style, want):
    assert format_amount(parse_amount(text), style) == want


def test_format_digits():
    a = parse_amount("₹12,34,56,789")
    assert format_amount(a) == str(a) == "₹12.3456789 Cr"
    assert format_amount(a, digits=2) == "~₹12.35 Cr"
    assert amount_wrangler.format(a, style="international", digits=1) == "~₹123.5 million"
    assert format_amount(Amount.of(-1), digits=0) == "-1"
    for wrong in ({"style": "roman"}, {"digits": -1}, {"digits": 1.5}):
        with pytest.raises(ValueError):
            format_amount(a, **wrong)


def test_star_import_keeps_the_builtin():
    names = {}
    exec("from amount_wrangler import *", names)
    assert "format" not in names and builtins.format(5, "03") == "005"
    assert all(hasattr(amount_wrangler, n) for n in amount_wrangler.__all__)


def test_command_line(capsys):
    assert main(["₹5.2 Cr"]) == 0
    assert capsys.readouterr().out == "52000000 INR  (₹5.2 Cr)\n"
    assert main(["₹5.2 Cr", "80 lakh", "--to", "million"]) == 0
    assert capsys.readouterr().out == "52\n8\n"
    assert main(["48,213.60", "--header", "(₹ in crore)", "--json"]) == 0
    assert json.loads(capsys.readouterr().out)["value"] == "482136000000"
    assert main(["5L", "₹5L"]) == 1
    out = capsys.readouterr()
    assert "litres" in out.err and "500000 INR" in out.out
    assert main(["5%", "--to", "crore"]) == 1
    for wrong in (["5", "--to", "dozen"], ["5", "--currency", "XXX"], []):
        assert main(wrong) == 2


def test_every_setting_an_error_names_can_be_given(capsys):
    assert main(["1.234", "--header", "in Mio. €", "--decimal-mark", ",", "--to", "million"]) == 0
    assert main(["1,23,456.00 Cr", "--cr", "credit", "--json"]) == 0
    out = capsys.readouterr().out.splitlines()
    assert out[0] == "1234" and json.loads(out[1])["value"] == "123456.00"
    call = {"text": "1.234", "header": "in Mio. €"}
    assert tool.call(call)["status"] == "unclear"
    assert tool.call({**call, "decimal_mark": ","})["value"] == "1234000000"
    for wrong in ({"decimal_mark": ";"}, {"cr": "x"}):
        with pytest.raises(tool.ToolInputError):
            tool.call({**call, **wrong})


def test_command_line_as_a_program():
    done = subprocess.run(
        [sys.executable, "-m", "amount_wrangler", "₹5.2 Cr"], capture_output=True, check=True
    )
    assert done.stdout.decode("utf-8").startswith("52000000 INR  (₹5.2 Cr)")


def test_tool():
    answer = tool.call({"text": "2,871", "header": "(US$ in millions, except per share data)",
                        "label": "Operating income"})
    assert answer["status"] == "ok" and answer["value"] == "2871000000"
    assert answer["indian"] == "US$287.1 Cr" and answer["international"] == "US$2.871 billion"
    assert tool.call({"text": "5L"})["readings"] == ["500000", "5 litres"]
    assert tool.call({"text": "₹5-6 lakh"})["low"] == "500000"
    assert "currency" not in tool.call({"text": "5%", "header": None})
    assert 'cr="crore"' in tool.call({"text": "1,234.50 Cr"})["reason"]
    for wrong in ({}, {"text": 5}, {"text": "5", "scale": "x"}, {"text": "5", "basis": "nett"},
                  {"text": "5", "default_currency": "XXX"}):
        with pytest.raises(tool.ToolInputError):
            tool.call(wrong)
    schema = tool.definition()["input_schema"]
    assert schema["required"] == ["text"]
    for text in ("₹5 Cr", "5L", "$5", "5-6k", "5%"):
        assert set(tool.call({"text": text})) <= set(tool.OUTPUT_SCHEMA["properties"])


def test_the_tools_for_texts():
    text = "Sales were over \u20ac4.2 million, up 9%, or 5L."
    found = tool.run("find_amounts", {"text": text})["amounts"]
    assert [one["status"] for one in found] == ["assumed", "ok", "unclear"]
    assert (found[0]["value"], found[0]["limit"]) == ("4200000", "over")
    checked = tool.run("check_text", {"text": text, "sources": ("\u20ac4,200,000", "8%")})
    assert [one["status"] for one in checked["figures"]] == ["assumed", "missing", "unclear"]
    assert checked["figures"][0]["sources"] == [0]
    for wrong in ({"text": text}, {"text": text, "sources": "9%"}, {"text": text, "sources": [9]},
                  {"text": text, "sources": ["5L"]}):
        with pytest.raises(tool.ToolInputError, match="source"):
            tool.run("check_text", wrong)
    with pytest.raises(tool.ToolInputError, match="unknown tool"):
        tool.run("other", {"text": text})
    with pytest.raises(tool.ToolInputError, match="unknown tool"):
        tool.output_schema("other")
    assert [one["name"] for one in tool.definitions()] == [
        "parse_amount", "find_amounts", "check_text"
    ]


def test_mcp_server_over_stdio():
    pytest.importorskip("mcp")
    import anyio
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client

    async def talk():
        server = StdioServerParameters(
            command=sys.executable, args=["-m", "amount_wrangler.mcp_server"]
        )
        with anyio.fail_after(120):  # starting Python is slow on a busy machine
            async with stdio_client(server) as (read, write), ClientSession(read, write) as s:
                await s.initialize()
                tools = await s.list_tools()
                good = await s.call_tool("parse_amount", {"text": "5.2", "header": "₹ in crore"})
                bad = await s.call_tool("parse_amount", {"text": 5})
                draft = {"text": "Sales were \u20ac4.3 million.", "sources": ["\u20ac4.2 million"]}
                checked = await s.call_tool("check_text", draft)
                return tools, good, bad, checked

    tools, good, bad, checked = anyio.run(talk)
    assert [t.name for t in tools.tools] == ["parse_amount", "find_amounts", "check_text"]
    assert checked.structured_content["figures"][0]["status"] == "missing"
    assert json.loads(good.content[0].text)["value"] == "52000000"
    assert bad.is_error
