"""Amounts written for a column, and checked against what they were taken from."""

import json
from decimal import Decimal
from pathlib import Path

import pytest
from hypothesis import given, strategies as st

from amount_wrangler import (
    Amount,
    AmountError,
    NotAnAmount,
    TypeMismatch,
    agrees,
    choose_unit,
    find_agreeing,
    format_amount,
    parse_amount,
    strict_mode,
)

CASES = Path(__file__).parents[2] / "tests/fixtures"
FORMAT = json.loads((CASES / "format.json").read_text(encoding="utf-8"))
UNITS = json.loads((CASES / "choose_unit.json").read_text(encoding="utf-8"))
SOURCE = "₹134.31 Cr"


@pytest.mark.parametrize("case", FORMAT, ids=lambda c: c["expect"])
def test_format_case(case):
    amount = Amount.of(Decimal(case["value"]), case["currency"])
    assert format_amount(amount, **case["settings"]) == case["expect"]


@pytest.mark.parametrize("case", UNITS)
def test_unit_case(case):
    values = [v if v is None else Decimal(v) for v in case["values"]]
    assert choose_unit(values, case["style"], by=case["by"]) == case["expect"]


def test_a_unit_can_be_passed_on():
    rupees = [Amount.of(v, "INR") for v in (250, 1200000, 35000000)]
    assert choose_unit(rupees) == "Cr" and choose_unit(rupees, names="full") == "crore"
    assert choose_unit([Amount.of(35000000, "USD"), *rupees]) == "M"
    assert choose_unit([1.5e6, float("nan")], names="full") == "million"
    small = [Amount.of(v, "USD") for v in (5, 60)]
    assert [format_amount(a, unit=choose_unit(small), digits=2) for a in small] == [
        "US$5.00", "US$60.00",
    ]
    percent = parse_amount("12.5%")
    assert format_amount(percent, unit="one", digits=2) == "12.50%"
    assert format_amount(parse_amount("€5-7 million"), unit="M", digits=1) == "€5.0 M to €7.0 M"
    for wrong in (lambda: choose_unit([percent]), lambda: format_amount(percent, unit="M")):
        with pytest.raises(TypeMismatch):
            wrong()


@pytest.mark.parametrize("settings", [
    {"unit": "m"}, {"unit": "Zillion"}, {"unit_name": False}, {"step_down": True},
    {"unit": "M", "step_down": True, "unit_name": False}, {"symbol": "€"}, {"symbol": "A$"},
])
def test_a_setting_that_would_mislead_is_refused(settings):
    with pytest.raises(ValueError):
        format_amount(Amount.of(5000000, "USD"), **settings)


def test_a_symbol_does_not_settle_an_open_currency():
    with pytest.raises(ValueError):
        format_amount(parse_amount("$5 million"), symbol="US$")
    with pytest.raises(ValueError):
        format_amount(Amount.of(5), symbol="$")


@given(
    st.integers(-10**15, 10**15), st.sampled_from(["USD", "INR", "EUR", "SEK", None]),
    st.sampled_from(["one", "K", "L", "M", "Cr", "B", "T", "million", "crore"]), st.integers(0, 4),
)
def test_a_column_never_reads_back_as_another_amount(value, currency, unit, digits):
    amount = Amount.of(value, currency)
    text = format_amount(amount, unit=unit, digits=digits)
    try:
        back = parse_amount(text)
    except AmountError:
        return  # "₹1,250.00 Cr" may be a credit, "5 L" litres
    if back.value:
        assert agrees(back, amount), text


@pytest.mark.parametrize(("written", "source", "how"), [
    ("₹134.31 Cr", SOURCE, "exact"), ("₹1.3431 billion", SOURCE, "exact"),
    ("₹13,431 lakh", SOURCE, "exact"), ("₹134.310 Cr", SOURCE, "exact"),
    ("₹134 Cr", SOURCE, "rounded"), ("₹1.34 billion", SOURCE, "rounded"),
    ("₹1.3 billion", SOURCE, "rounded"), ("₹135 Cr", SOURCE, "value"),
    ("₹1.35 billion", SOURCE, "value"), ("₹143.31 Cr", SOURCE, "value"),
    ("₹134.31 L", SOURCE, "value"), ("₹134.3057 Cr", SOURCE, "more digits"),
    ("₹134.3199 Cr", SOURCE, "value"), ("$134.31 Cr", SOURCE, "currency"),
    ("134.31 Cr", SOURCE, "exact"), ("-₹134.31 Cr", SOURCE, "value"),
    ("₹134.31 Cr net", SOURCE, "exact"), ("₹134.31 Cr net", SOURCE + " gross", "basis"),
    ("12.5%", "12.48%", "rounded"), ("12.5%", "12.5", "kind"), ("₹125 Cr", "₹125.00 Cr", "exact"),
    ("₹2,000", "₹1,999.60", "rounded"), ("₹2,000", "₹1,960", "value"), ("2.7%", "2.65%", "rounded"),
    ("-2.7%", "-2.65%", "rounded"), ("₹0.00 Cr", "₹1,480", "value"), ("$0", "$0", "exact"),
    ("$5", "$0", "value"), ("$5-7 million", "$6 million", "range"),
    ("$5-7 million", "$4.9-7.1 million", "rounded"), ("$5-7 million", "$4.9-7.9 million", "value"),
])
def test_agrees(written, source, how):
    answer = agrees(written, source)
    assert answer.how == how and bool(answer) is answer.agrees is (how in ("exact", "rounded"))


def test_agrees_says_what_it_assumed_and_how_far_off_it_is():
    assert agrees("134.31 Cr", SOURCE).notes == (
        "the written amount has no currency; it was taken as INR",
    )
    coarse = agrees("₹1 billion", SOURCE)
    assert coarse and coarse.error == Decimal("0.255454") and "26%" in coarse.notes[0]
    assert agrees("₹1 billion", SOURCE, max_error="0.05").how == "too coarse"
    assert agrees("₹1.34 billion", SOURCE, max_error="0.05").notes == ()
    assert agrees("₹134 Cr", Amount.of(1343056789, "INR")).how == "rounded"
    assert agrees(Amount.of(5, "USD"), Amount.of(Decimal("5.2"), "USD")).how == "rounded"
    with strict_mode():
        assert agrees("134.31 Cr", SOURCE).how == "currency"
        assert agrees("₹134.31 Cr net", SOURCE).how == "basis"


def test_agrees_with_many():
    found = find_agreeing("₹1.34 billion", iter([SOURCE, "₹143 Cr", "12%", "₹134 Cr"]))
    assert [i for i, _ in found] == [0, 3]
    with pytest.raises(NotAnAmount):
        agrees("nothing", SOURCE)
    for wrong in ((5, SOURCE, None), ("$5", "$5", 0.05)):
        with pytest.raises(TypeError):
            agrees(wrong[0], wrong[1], max_error=wrong[2])
    with pytest.raises(ValueError):
        agrees("$5", "$5", max_error="-1")
