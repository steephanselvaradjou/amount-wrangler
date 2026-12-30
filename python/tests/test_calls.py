"""Calls from the edges of Python: other types, other mappings, and numbers without end."""

import json
import pickle
import sys
import threading
import time
from collections import UserDict
from decimal import Decimal
from types import MappingProxyType

import pytest

from amount_wrangler import (
    Amount,
    Scale,
    check_text,
    detect_scale,
    diagnose,
    find_amounts,
    format_amount,
    parse_amount,
    tool,
    total,
)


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


def test_a_number_at_the_limit_raises_no_panic():
    # A panic is a BaseException, which "except Exception" does not catch.
    amount = Amount.of(Decimal("1E-999998"), "USD")
    assert amount.to("million") == Decimal("1E-1000004")
    assert format_amount(amount, unit="M", digits=2).startswith("US$0.0")


def test_a_total_of_many_different_notes_is_fast():
    amounts = [Amount(Decimal(i), Decimal(i), notes=[f"note {i}"]) for i in range(20_000)]
    start = time.perf_counter()
    answer = total(amounts)
    assert time.perf_counter() - start < 2  # it took over ten seconds
    assert answer.low == sum(range(20_000))
    assert list(answer.notes) == [f"note {i}" for i in range(20_000)]


def test_a_minus_in_words_is_checked():
    (found,) = check_text("EBITDA was negative \u20ac5 million.", ["\u20ac5 million"])
    assert found.status == "unclear"
    (found,) = check_text("EBITDA was negative \u20ac5 million.", ["-\u20ac5 million"])
    assert found.status == "assumed"
    assert [note.code for note in found.notes] == ["minus_in_words"]


def longest_wait(work):
    """How long another thread had to stand still while `work` ran, and how long that took."""
    longest, done = 0.0, threading.Event()

    def watch():
        nonlocal longest
        last = time.perf_counter()
        while not done.is_set():
            time.sleep(0.001)
            now = time.perf_counter()
            longest, last = max(longest, now - last), now

    thread = threading.Thread(target=watch)
    thread.start()
    start = time.perf_counter()
    work()
    took = time.perf_counter() - start
    done.set()
    thread.join()
    return longest, took


def test_checking_a_long_text_lets_other_threads_run():
    text = "Revenue was \u20ac4.21 million, up 12.4% from \u20ac3.9 million. " * 20_000
    waited, took = longest_wait(lambda: check_text(text, ["\u20ac4.21 million"]))
    assert waited < took / 2


def test_a_note_is_shared_and_does_not_change():
    first, second = (parse_amount(text).notes[0] for text in ("$5", "$6"))
    assert first is second and first.code == "open_currency"
    with pytest.raises(AttributeError, match="does not change"):
        first.code = "other"
    again = pickle.loads(pickle.dumps(first))
    assert (again, again.code) == (first, first.code)


def test_a_scale_reads_the_same_with_and_without_other_settings():
    scale = detect_scale("(\u20ac in millions, except per share data)")
    for text in ("5", "1.234", "$5", "5%"):
        alone, more = diagnose(text, scale=scale), diagnose(text, scale=scale, cr="crore")
        assert (alone, alone.notes) == (more, more.notes)
