"""Texts that differ only in their digits skip the rules, and have to get the same answer."""

import random
from decimal import Decimal, localcontext

import pytest

from amount_wrangler import AmountError, Scale, detect_scale, parse, parse_amount

BEFORE = ("", "$", "€", "(", "-", "USD ", "TEUR ", "Rs.", "R", "~", "$(", "approx ", ".",
          "Mio. EUR ")
AFTER = ("", "M", "k", " million", " crore", "%", " bps", ")", " Mio. €", " €", " Cr", "/-", " net",
         " MEUR")
NUMBERS = ("5", "50", "500", "5000", "5,000", "1,234,567", "12,34,567", "5.5", "5.50", "5.555",
           "0.5", "0.50", "0.05", "0", "0.00", "00.5", "1.234,56", "5,5", "1.234.567", "5.")
SETTINGS = (
    {}, {"decimal_mark": ","}, {"scale": "(US$ in millions, except per share data)"},
    {"scale": "Mio. €"}, {"scale": "(in thousands)", "label": "Revenue"},
    {"default_currency": "EUR"},
    {"scale": "(in millions)", "label": "Diluted EPS"}, {"cr": "credit"}, {"basis": "net"},
)


def answer(read, *args, **settings):
    try:
        a = read(*args, **settings)
    except (AmountError, ValueError) as exc:
        return type(exc), str(exc)
    return (str(a.low), str(a.high), a.kind, a.currency, a.currency_options, a.basis, a.approximate,
            str(a.quantum), a.confidence, a.notes, a.text)


def by_the_rules(text, *, scale=None, label=None, basis=None, default_currency=None,
                 decimal_mark=None, cr=None):
    return parse._parse(text, scale, label, basis, default_currency, decimal_mark, cr)


@pytest.mark.parametrize("settings", SETTINGS, ids=str)
def test_a_remembered_form_answers_as_the_rules_do(settings):
    pick = random.Random(7)
    parse._FORMS.clear()
    for before in BEFORE:
        for after in AFTER:
            for number in pick.sample(NUMBERS, 5):
                first = before + number + after
                answer(parse_amount, first, **settings)
                for digits in ("0123456789", "00005"):
                    text = "".join(pick.choice(digits) if c.isdigit() else c for c in first)
                    assert answer(parse_amount, text, **settings) == answer(
                        by_the_rules, text, **settings
                    ), text


def test_the_rules_run_once_for_a_form(monkeypatch):
    parse._FORMS.clear()
    runs = []
    rules = parse._parse
    monkeypatch.setattr(parse, "_parse", lambda *a: runs.append(a[0]) or rules(*a))
    for i in range(100, 200):
        assert parse_amount(f"${i}.5M").value == Decimal(i * 1_000_000 + 500_000)
    assert runs == ["$100.5M"]


def test_equal_scales_with_another_text_are_kept_apart():
    german, english = detect_scale("Mio. €"), detect_scale("(€ in millions)")
    assert german == english
    parse_amount("1.234", scale=english)
    with pytest.raises(AmountError):
        parse_amount("1.234", scale=german)


def test_what_is_remembered_stays_small():
    for i in range(parse._MOST_FORMS + 50):
        parse_amount("5", scale=Scale(1000), label=f"Revenue {'x' * (i % 90)}{i}")
    assert len(parse._FORMS) <= parse._MOST_FORMS


def test_the_callers_decimal_precision_does_not_matter():
    parse_amount("$123,456.71M")
    with localcontext() as context:
        context.prec = 3
        assert parse_amount("$987,654.32M").value == Decimal("987654320000")
        assert parse_amount("($987,654.32)").value == Decimal("-987654.32")


def test_a_setting_that_cannot_be_remembered_is_still_refused():
    with pytest.raises((TypeError, ValueError)):
        parse_amount("5", default_currency=["USD"])
