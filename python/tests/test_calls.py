"""Calls from the edges of Python: other types, other mappings, and numbers without end."""

import json
import sys
from collections import UserDict
from decimal import Decimal
from types import MappingProxyType

import pytest

from amount_wrangler import Amount, Scale, find_amounts, parse_amount, tool


def test_the_tool_says_what_is_wrong_with_any_argument():
    for label in (5, True, float("nan"), 10**5000, ["Tax"], object(), b"Tax"):
        with pytest.raises(tool.ToolInputError, match="'label' must be a string"):
            tool.call({"text": "5", "label": label})
    for wrong in (None, "text", [("text", "5")], 5):
        with pytest.raises(tool.ToolInputError, match="must be an object"):
            tool.call(wrong)
    with pytest.raises(tool.ToolInputError):
        tool.call({"text": "5", 5: "5"})


def test_the_tool_takes_any_mapping_and_any_text():
    plain = tool.call({"text": "$5m"})
    assert tool.call(MappingProxyType({"text": "$5m"})) == plain
    assert tool.call(UserDict(text="$5m", label=None)) == plain
    for half in ("abc \ud83d", "\udc00", "\\ud83d"):
        answer = tool.call({"text": half})
        assert answer["status"] == "refused"
        json.dumps(answer)


def test_numbers_too_large_to_hold():
    for text in ("1E+3000000000", "1E+2000000000", "1E-1000000"):
        with pytest.raises(ValueError, match="too large or too small|finite"):
            Amount.of(Decimal(text))
    assert Amount.of(Decimal("1E+50")).low == Decimal("1E+50")
    with pytest.raises(ValueError, match="finite"):
        Amount.of(Decimal("Infinity"))


def test_an_empty_basis_is_wrong_everywhere():
    for call in (parse_amount, find_amounts):
        with pytest.raises(ValueError):
            call("\u20ac5 million", basis="")


def test_notes_may_be_plain_text():
    amount = Amount(Decimal(5), Decimal(5), notes=("from the bank",))
    assert amount.notes == ("from the bank",) and amount.notes[0].code == "other"
    assert Amount(Decimal(5), Decimal(5), notes=["one"]).notes == ("one",)


def test_the_classes_are_final():
    for one in (Amount, Scale):
        with pytest.raises(TypeError):
            type("Mine", (one,), {})


def test_long_headers_are_not_kept():
    resource = pytest.importorskip("resource")  # not on Windows

    def most() -> int:
        size = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
        return size if sys.platform == "darwin" else size * 1024

    before = most()
    for i in range(400):
        with pytest.raises(ValueError):
            parse_amount("5", scale=f"{i}" + "x" * 500_000)
    assert most() - before < 100_000_000
