"""Checking a text against its sources, and writing a column's header."""

import contextlib
from decimal import Decimal
from itertools import product
from string import ascii_uppercase

import pytest

from amount_wrangler import (
    Amount,
    check_text,
    choose_unit,
    detect_scale,
    find_amounts,
    format_amount,
    format_header,
    strict_mode,
)

#: Every code of ISO 4217 that the library knows, and those that are also words or names.
UNITS = {
    "one": 0, "K": 3, "thousand": 3, "L": 5, "lakh": 5, "M": 6, "mn": 6, "million": 6, "Cr": 7,
    "crore": 7, "B": 9, "bn": 9, "billion": 9, "T": 12, "trillion": 12,
}
ALSO_WORDS = {
    "ALL", "AMD", "BAM", "BIF", "BOB", "CDF", "CUP", "CVE", "ERN", "GIP", "MDL", "NIO", "SBD",
    "SDG", "SLE", "SOS", "SSP", "STN", "TMT", "TOP",
}


def codes():
    for letters in product(ascii_uppercase, repeat=3):
        code = "".join(letters)
        with contextlib.suppress(ValueError):
            yield Amount.of(1, code).currency


CODES = set(codes())

SOURCES = ["US$1,343.1 million", "-US$20 million", "12.5%", "US$5 million", "€2.00 bn",
           "US$10 million", "US$12 million", "US$0"]


@pytest.mark.parametrize(("text", "status", "sources"), [
    ("$1.34 billion", "ok", (0,)), ("$1,343.1 million", "ok", (0,)),
    ("$1.35 billion", "missing", ()), ("$1.343100 billion", "ok", (0,)),
    ("$1.3432 billion", "missing", ()),
    ("up 12.5%", "ok", (2,)), ("up 13.1%", "missing", ()),
    ("over $5 million", "assumed", (3,)), ("over $4.9 million", "unclear", ()),
    ("over $1.34 billion", "unclear", ()), ("a loss of $20 million", "unclear", ()),
    ("-$20 million", "ok", (1,)), ("€2 billion", "ok", (4,)), ("£2 billion", "missing", ()),
    ("$10-12 million", "assumed", (5, 6)), ("$10-13 million", "missing", ()),
    ("$1 billion", "assumed", (0,)), ("$5 mil", "unclear", ()), ("$0", "ok", (7,)),
    ("five million dollars", "unclear", ()),
])
def test_a_figure_is_looked_up_in_the_sources(text, status, sources):
    [figure] = check_text(text, SOURCES, default_currency="USD")
    assert (figure.status, figure.sources) == (status, sources)
    assert figure.supported is (status in ("ok", "assumed"))
    assert bool(figure.notes) is (status != "ok")


def test_every_figure_is_reported_in_order_and_plain_numbers_are_not():
    text = "In 2025, 1,200 customers paid $5 million, or €7 million, 12.5% more."
    checked = check_text(text, SOURCES, default_currency="USD")
    assert [(c.found.text, c.status) for c in checked] == [
        ("$5 million", "ok"), ("€7 million", "missing"), ("12.5%", "ok"),
    ]


def test_a_source_can_be_a_text():
    report = "Net sales were €4.52 billion. Costs were €3 mil."
    [good, bad] = check_text("Sales of €4.5 billion, costs of €3 million", find_amounts(report))
    assert (good.status, good.sources, bad.status) == ("ok", (0,), "missing")


def test_rounding_can_be_limited():
    assert check_text("€1 billion", ["€1.34 billion"])[0].supported
    assert check_text("€1 billion", ["€1.34 billion"], max_error="0.05")[0].status == "missing"


def test_the_unit_of_the_text_can_be_given():
    [figure] = check_text("Cash was $510.", ["US$510 million"], scale="(US$ in millions)")
    assert figure.status == "assumed"


def test_what_only_one_side_states_is_noted_and_not_enough_in_strict_mode():
    assert check_text("5 million", ["€5 million"])[0].status == "assumed"
    with strict_mode():
        assert check_text("5 million", ["€5 million"])[0].status == "missing"


@pytest.mark.parametrize(("text", "source", "status"), [
    ("$5 million net", "US$5 million net", "ok"), ("$5 million net", "US$5 million", "assumed"),
    ("$5 million net", "US$5 million gross", "unclear"),
    ("$5 million", "US$5 million net", "assumed"),
    ("$6 million net", "US$5 million gross", "missing"),
])
def test_gross_and_net_are_not_the_same_figure(text, source, status):
    assert check_text(text, [source], default_currency="USD")[0].status == status


def test_wrong_sources_and_settings_raise():
    for sources in ("€5 million", [5], [None], [5.0]):
        with pytest.raises(TypeError):
            check_text("€5 million", sources)
    with pytest.raises(ValueError):
        check_text("no figures", [], max_error="-1")
    assert check_text("no figures", []) == []
    assert check_text("€5 million", [])[0].status == "missing"


@pytest.mark.parametrize("unit", UNITS)
def test_a_header_reads_back(unit):
    for code in sorted(CODES - ALSO_WORDS):
        scale = detect_scale(format_header(unit, code))
        assert (scale.places, scale.currency) == (UNITS[unit], code)
    header = format_header(unit)
    assert header == "" if unit == "one" else detect_scale(header).places == UNITS[unit]


def test_the_codes_that_are_also_words():
    assert len(CODES) == 155 and len(ALSO_WORDS) == 20  # as format_header says
    assert all(detect_scale(format_header("M", code)) is None for code in ALSO_WORDS)


def test_a_column_and_its_header_give_the_amounts_back():
    column = [Amount.of(n, "USD") for n in (250_000, -1_200_000, 35_000_000, 4_000)]
    unit = choose_unit(column)
    header = format_header(unit, "USD")
    cells = [format_amount(a, unit=unit, digits=2, symbol=False, unit_name=False) for a in column]
    assert (header, cells) == ("(US$ M)", ["0.25", "-1.20", "35.00", "0.004"])
    assert [detect_scale(header).apply(c, decimal_mark=".") for c in cells] == column


def test_a_header_with_another_mark():
    assert format_header("million", "USD", symbol="$") == "($ million)"
    assert format_header("M") == "(in millions)"
    assert format_header("T", "NOK") == "(NOK trillion)"
    for wrong in ({"unit": "x"}, {"currency": "XXX"}, {"symbol": "$"},
                  {"currency": "EUR", "symbol": "$"}):
        with pytest.raises(ValueError):
            format_header(**wrong)


@pytest.mark.parametrize(("value", "unit", "digits", "text"), [
    ("40000", "M", 2, "€0.04 M"), ("4000", "M", 2, "€0.004 M"), ("-900", "M", 2, "-€0.0009 M"),
    ("1234", "M", 2, "~€0.0012 M"), ("4999.99", "M", 2, "~€0.005 M"), ("5000", "M", 2, "~€0.01 M"),
    ("0", "M", 2, "€0.00 M"), ("0.4", None, 0, "€0.4"), ("0.5", None, 0, "~€1"),
])
def test_an_amount_that_is_not_zero_is_never_written_as_zero(value, unit, digits, text):
    assert format_amount(Amount.of(Decimal(value), "EUR"), unit=unit, digits=digits) == text


def test_a_small_percentage_is_not_written_as_zero():
    assert format_amount(Amount.of(Decimal("0.004"), kind="percent"), digits=2) != "0%"
