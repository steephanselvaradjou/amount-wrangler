"""Settings are worked out once and kept. No call may get those of another."""

from decimal import Decimal, localcontext

import pytest

from amount_wrangler import AmountError, Scale, detect_scale, parse_amount


def test_equal_scales_with_another_text_are_kept_apart():
    german, english = detect_scale("Mio. €"), detect_scale("(€ in millions)")
    assert german == english
    parse_amount("1.234", scale=english)
    with pytest.raises(AmountError):
        parse_amount("1.234", scale=german)


def test_each_call_gets_its_own_settings():
    header = "(US$ in millions, except per share data)"
    for _ in range(2):
        assert parse_amount("5").value == 5
        assert parse_amount("5", scale=header, label="Revenue").value == 5_000_000
        assert parse_amount("5", scale=header, label="Diluted EPS").value == 5
        assert parse_amount("5", scale="(in thousands)", label="Revenue").value == 5_000
        assert parse_amount("5", default_currency="eur").currency == "EUR"
        assert parse_amount("5", default_currency="USD").currency == "USD"
        assert parse_amount("1.234", decimal_mark=",").value == 1234
        assert parse_amount("1.234", decimal_mark=".").value == Decimal("1.234")
        assert parse_amount("5", basis="net").basis.value == "net"


def test_many_rows_do_not_get_in_each_others_way():
    for i in range(3000):  # more than are kept
        label = "Diluted EPS" if i % 3 == 0 else f"Revenue {i}"
        amount = parse_amount("5", scale=Scale(1000), label=label) if i % 3 else None
        assert amount is None or amount.value == 5000
        if i % 3 == 0:
            with pytest.raises(AmountError):
                parse_amount("5", scale=Scale(1000), label=label)


def test_the_callers_decimal_precision_does_not_matter():
    with localcontext() as context:
        context.prec = 3
        assert parse_amount("$987,654.32M").value == Decimal("987654320000")
        assert parse_amount("($987,654.32)").value == Decimal("-987654.32")


@pytest.mark.parametrize("wrong", [
    {"default_currency": ["USD"]}, {"default_currency": "XXX"}, {"decimal_mark": ";"},
    {"cr": 5}, {"basis": "nett"}, {"scale": 5}, {"label": 5},
])
def test_a_wrong_setting_is_refused(wrong):
    with pytest.raises((TypeError, ValueError)):
        parse_amount("5", **wrong)
