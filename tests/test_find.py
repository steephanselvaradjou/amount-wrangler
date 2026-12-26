"""Amounts inside a longer text."""

import time

import pytest
import run
from hypothesis import given, strategies as st

from amount_wrangler import Kind, diagnose, find_amounts


def spell(found):
    """``5000000 USD ~``, ``10..25 %`` or the status, for one amount."""
    a = found.amount
    if a is None:
        return found.reading.status
    ends = f"{a.low:f}..{a.high:f}" if a.is_range else f"{a.low:f}"
    unit = "%" if a.kind is Kind.PERCENT else a.currency or ("?" if a.currency_options else "-")
    return f"{ends} {unit}{' ~' if a.approximate else ''}"


@pytest.mark.parametrize(("text", "want"), [
    # The examples of the request.
    ("Sales were ₹1.25 billion in FY2025-26, up 12.5%.",
     [("₹1.25 billion", "1250000000 INR"), ("12.5%", "12.5 %")]),
    ("policies with a sum insured over 5 crore", [("5 crore", "50000000 -")]),
    ("Sales were ₹13.43 Cr.", [("₹13.43 Cr", "134300000 INR")]),
    ("$2.5M, €800k and 12%",
     [("$2.5M", "2500000 ?"), ("€800k", "800000 EUR"), ("12%", "12 %")]),
    ("claims between 10 and 25 lakh", [("10 and 25 lakh", "1000000..2500000 -")]),
    ("top 5 states by sales", []), ("orders placed on 15 March 2026", []),
    ("Q1 FY25 against Q1 FY24", []), ("the last 30 days", []), ("item A-2500K", []),
    ("we paid 5m for it", [("5m", "unclear")]),
    ("it cost ₹61,2.4 lakh", [("₹61,2.4 lakh", "refused")]),
    ("₹45.20 L", [("₹45.20 L", "4520000 INR")]),
    # Said in words: found, and not read.
    ("more than five crore", [("five crore", "refused")]),
    ("about two and a half million dollars", [("two and a half million dollars", "refused")]),
    ("half a million rupees, a billion", [("half a million rupees", "refused"),
                                          ("a billion", "refused")]),
    # Where the currency belongs.
    ("in 2025 USD 5 million", [("USD 5 million", "5000000 USD")]),
    ("500 USD 200 EUR", [("500 USD", "500 USD"), ("200 EUR", "200 EUR")]),
    ("$5 million US dollars", [("$5 million US dollars", "5000000 USD")]),
    ("U.S. $5 million", [("U.S. $5 million", "5000000 USD")]),
    ("€100 USD", [("€100 USD", "refused")]), ("₹12%", [("₹12%", "refused")]),
    # Ranges, and changes that are not.
    ("₹5-10 crore, 5 to 7%, 50k-60k", [("₹5-10 crore", "50000000..100000000 INR"),
     ("5 to 7%", "5..7 %"), ("50k-60k", "50000..60000 -")]),
    ("$1,500-2,500", [("$1,500-2,500", "1500..2500 ?")]),
    ("from $5 million to $7 million", [("$5 million", "5000000 ?"), ("$7 million", "7000000 ?")]),
    ("up 10% to $5 million", [("10%", "10 %"), ("$5 million", "5000000 ?")]),
    ("in 2024 - 5 million", [("5 million", "5000000 -")]),
    ("item 5 - $10 million", [("$10 million", "10000000 ?")]),
    # Signs, and brackets.
    ("fell -5% and -₹5 crore", [("-5%", "-5 %"), ("-₹5 crore", "-50000000 INR")]),
    ("$56 million and ($82) million", [("$56 million", "56000000 ?"),
                                       ("($82) million", "-82000000 ?")]),
    ("$(5.2) million", [("$(5.2) million", "-5200000 ?")]),
    ("€ -640k", [("€ -640k", "-640000 EUR")]),
    ("₹270 Cr (US$32 million)", [("₹270 Cr", "2700000000 INR"), ("US$32 million", "32000000 USD")]),
    # A word that changes the size is never dropped.
    ("$5 mil, $5 millon", [("$5 mil", "refused"), ("$5 millon", "refused")]),
    ("R$ 5 mi", [("R$ 5 mi", "refused")]), ("$5x or $5m2", [("$5x", "refused"),
                 ("$5m2", "unclear")]),
    ("5 million pounds, 50 cents", [("5 million pounds", "refused"), ("50 cents", "refused")]),
    ("up 6 percentage points", [("6 percentage", "refused")]),
    ("1 crore 25 lakh 10 thousand", [("1 crore 25 lakh 10 thousand", "12510000 -")]),
    ("25 L of milk, 50 k", [("25 L", "unclear"), ("50 k", "unclear")]),
    # No amounts.
    ("5 T-shirts, 5 M&M's, 401(k), 10-K, Rule 10b5-1, 20 M66 miners, 5 miles, 10:30", []),
    ("a $800 364-day loan", [("$800", "800 ?")]),
    # Other languages.
    ("12,5 millions d'euros", [("12,5 millions d'euros", "12500000 EUR")]),
    ("3 miles de millones de euros", [("3 miles de millones de euros", "3000000000 EUR")]),
    ("500 tys. zł, 5 mkr.", [("500 tys. zł", "500000 PLN"), ("5 mkr", "5000000 ?")]),
    ("5\nmillion dollars", [("5\nmillion dollars", "5000000 ?")]),
])
def test_found(text, want):
    found = find_amounts(text)
    assert [(f.text, spell(f)) for f in found] == want
    assert all(text[f.start:f.end] == f.text == f.reading.text for f in found)


@pytest.mark.parametrize(("text", "limit", "note"), [
    ("over 5 crore", "over", "a limit"), ("at least about $5m", "at least", "a limit"),
    ("$5m or more", "or more", "a limit"), ("$5 million+", "+", "a limit"),
    ("$5 per share", "", "a rate"), ("$5/user", "", "a rate"),
    ("a 10K run", "", "taken as a scale"),
    ("a loss of ($5)", "", "in brackets"),
])
def test_what_stands_around_an_amount_is_reported(text, limit, note):
    (found,) = find_amounts(text)
    assert found.limit == limit and found.reading.status == "assumed"
    assert note in " ".join(found.reading.notes) and found.amount.confidence < 1


def test_about():
    for text in ("about $5m", "~$5m", "$5m approx.", "₹~5 Cr"):
        assert find_amounts(text)[0].amount.approximate, text


def test_settings():
    assert find_amounts("cost 45 L", default_currency="INR")[0].amount.value == 4500000
    assert find_amounts("cost 12,50 €", decimal_mark=",")[0].amount.low * 2 == 25
    found = [f.text for f in find_amounts("5 of 1,234 at $3", plain_numbers=True)]
    assert found == ["5", "1,234", "$3"]
    with pytest.raises(ValueError):
        find_amounts("nothing here", decimal_mark=";")
    with pytest.raises(TypeError):
        find_amounts(5)


CASES = [c for name in ("corpus.jsonl", "heldout.jsonl") for c in run.load(name)
         if not c.get("header") and c["text"].strip()]


def test_an_amount_in_a_sentence_is_the_amount_alone():
    """Or it is found as several, or reported: never as one other amount without a note."""
    for case in CASES:
        currency = case.get("default_currency")
        alone = diagnose(case["text"], default_currency=currency).amount
        found = find_amounts(f"We saw {case['text']} in the year.", default_currency=currency)
        if alone is None or len(found) != 1 or found[0].amount is None:
            continue
        got = found[0].amount
        same = (got.low, got.high, got.kind) == (alone.low, alone.high, alone.kind)
        bracketed = case["text"].startswith("(") and got.low == -alone.low
        assert same or bracketed, case


@given(st.lists(st.sampled_from(
    ["$", "€", "₹", "5", "1,234", "12.5", "%", "million", "Cr", "k", "-", "to", "and", "between",
     "(",
     ")", " ", " ", " ", "US$", "over", "about", "USD", "M", "x", ".", ",", "\n", "two", "tys.",
     "de"],
), max_size=25))
def test_places_are_in_order_and_do_not_overlap(parts):
    text = "".join(parts)
    end = 0
    for found in find_amounts(text, plain_numbers=True):
        assert end <= found.start < found.end <= len(text)
        assert text[found.start:found.end] == found.text
        end = found.end


def test_time_grows_with_the_length_of_the_text():
    for unit in (" ", "1", ",", "1,", "1 000 ", "$5-", "one ", "5 to ", "between 5 ", "(5) ", "\n"):
        started = time.perf_counter()
        find_amounts(unit * (30_000 // len(unit)))
        assert time.perf_counter() - started < 10, unit
