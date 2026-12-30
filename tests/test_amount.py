import copy
import dataclasses
import pickle
import warnings
from decimal import Decimal as D, localcontext

import pytest

from amount_wrangler import (
    AmbiguousAmount,
    Amount,
    Basis,
    BasisMismatch,
    CurrencyMismatch,
    Kind,
    MismatchError,
    RangeNotSupported,
    Scale,
    TypeMismatch,
    UnspecifiedWarning,
    parse_amount,
    strict_mode,
    total,
)


@pytest.fixture(autouse=True)
def warnings_are_errors():
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        yield


def test_lakh_and_crore_add_up():
    assert (parse_amount("₹1.2 Cr") + parse_amount("₹80 lakh")).value == 20_000_000


def test_crore_and_million_are_the_same_money():
    crore, million = parse_amount("₹5.2 Cr"), parse_amount("₹52 million")
    assert crore == million and hash(crore) == hash(million)
    assert crore.to("million") == 52 and million.to("crore") == D("5.2")
    assert (crore + million).value == 104_000_000
    assert parse_amount("₹5 Cr") < million < parse_amount("₹53 million")


@pytest.mark.parametrize(("scale", "want"), [
    ("one", "150000000"), ("thousand", "150000"), ("lakh", "1500"), ("L", "1500"),
    ("million", "150"), ("M", "150"), ("crore", "15"), ("Cr", "15"), ("billion", "0.15"),
    ("lakh crore", "0.00015"), ("trillion", "0.00015"),
])
def test_to(scale, want):
    assert parse_amount("₹15 Cr").to(scale) == D(want)


def test_to_refuses_what_it_does_not_know():
    with pytest.raises(ValueError, match="unknown scale"):
        parse_amount("₹15 Cr").to("dozen")
    with pytest.raises(TypeMismatch):
        parse_amount("5%").to("crore")
    assert parse_amount("0.25%").to("bps") == 25


@pytest.mark.parametrize(("a", "b", "error"), [
    ("₹5 Cr", "$5 million", CurrencyMismatch),
    ("USD 5", "EUR 5", CurrencyMismatch),
    ("₹5 Cr", "US$5", CurrencyMismatch),
    ("$5", "Rs 5", CurrencyMismatch),
    ("₹5 Cr net", "₹80 lakh gross", BasisMismatch),
    ("₹5 lakh", "12%", TypeMismatch),
    ("12%", "₹5 lakh", TypeMismatch),
    ("₹5-6 lakh", "₹1 lakh", RangeNotSupported),
    ("₹1 lakh", "₹5-6 lakh", RangeNotSupported),
])
def test_mismatches(a, b, error):
    a, b = parse_amount(a), parse_amount(b)
    for combine in (
        lambda: a + b, lambda: a - b, lambda: a < b, lambda: a <= b, lambda: a > b,
        lambda: a >= b, lambda: total([a, b]), lambda: sum([a, b]),
    ):
        with pytest.raises(error):
            combine()
    assert a != b


def test_the_example_in_the_spec():
    a, b = parse_amount("₹5.2 Cr", basis="net"), parse_amount("80 lakh", basis="gross")
    assert a.value == D("52000000") and str(a.value) == "52000000"
    with pytest.raises(BasisMismatch, match="cannot add net and gross amounts"):
        a + b


@pytest.mark.parametrize("number", [5, D(5), 5.0, "5", None, True, 0.0])
def test_plain_numbers_do_not_mix(number):
    a = parse_amount("₹5")
    for combine in (lambda: a + number, lambda: number + a, lambda: a - number, lambda: a < number):
        with pytest.raises(TypeError):
            combine()
    assert a != number


def test_unspecified_warns_and_leaves_a_note():
    net, plain = parse_amount("₹5 Cr", basis="net"), parse_amount("₹1 Cr")
    with pytest.warns(UnspecifiedWarning, match="gross or net") as caught:
        result = net + plain
    assert caught[0].filename == __file__
    assert result.basis is Basis.NET and result.confidence == 0.8 and len(result.notes) == 1
    with pytest.raises(BasisMismatch):  # the assumption holds from here on
        result + parse_amount("₹1 Cr", basis="gross")
    with pytest.warns(UnspecifiedWarning, match="no currency"):
        assert (parse_amount("₹5") + parse_amount("5")).currency == "INR"
    with pytest.warns(UnspecifiedWarning, match="taken as USD"):
        assert (parse_amount("$5") + parse_amount("USD 5")).currency == "USD"


def test_strict_mode():
    net, plain = parse_amount("₹5 Cr", basis="net"), parse_amount("₹1 Cr")
    with strict_mode():
        with pytest.raises(BasisMismatch, match="strict"):
            net + plain
        with pytest.raises(CurrencyMismatch, match="strict"):
            parse_amount("₹5") + parse_amount("5")
        assert (plain + plain).value == 20_000_000
        with strict_mode(False), pytest.warns(UnspecifiedWarning):
            net + plain
    with pytest.raises(MismatchError):
        total([net, plain], strict=True)
    with pytest.warns(UnspecifiedWarning):
        total([net, plain])


def test_an_open_currency_stays_open():
    result = parse_amount("$5") + parse_amount("$6")
    assert result.currency is None and "USD" in result.currency_options


def test_total_and_sum():
    amounts = [parse_amount(t) for t in ("₹4.85 Cr", "₹62 lakh", "₹3.1 million")]
    assert total(amounts).value == sum(amounts).value == 57_800_000
    with pytest.raises(ValueError, match="nothing"):
        total([])
    with pytest.raises(TypeMismatch):
        total([5])


def test_adding_never_rounds():
    # The default decimal context keeps 28 digits and would drop the paisa.
    big = Amount.of(D("12345678901234567890123456789"))
    assert (big + Amount.of(D("0.01"))).value == D("12345678901234567890123456789.01")
    with pytest.raises(ValueError, match="too far apart"):
        Amount.of(D("1E+999999")) + Amount.of(D("0.01"))


def test_precision_is_kept_apart_from_the_value():
    fine, coarse = parse_amount("5.0 Cr"), parse_amount("5 Cr")
    assert fine == coarse
    assert (fine.quantum, coarse.quantum) == (1_000_000, 10_000_000)
    assert (fine + coarse).quantum == 10_000_000
    assert parse_amount("₹1,200.50").quantum == D("0.01")
    assert parse_amount("25 bps").quantum == D("0.01")


def test_signs():
    a = parse_amount("(₹1,200)")
    assert (-a).value == 1200 and abs(a).value == 1200 and abs(-a).value == 1200
    assert str((-Amount.of(0)).value) == "0"
    assert (a - a).value == 0


def test_approximate_carries_over():
    assert (parse_amount("~₹5 Cr") + parse_amount("₹1 Cr")).approximate


@pytest.mark.parametrize("text, low", [
    ("₹5 to ₹10 K", 5_000), ("US$250 - US$500 million", 250_000_000), ("US$1 to US$10 bn", 10**9),
    ("between €2.5 and €2.7 billion", 2_500_000_000),
])
def test_a_currency_on_both_sides_leaves_a_note(text, low):
    r = parse_amount(text)
    assert (r.low, r.confidence) == (low, 0.8)
    assert "share the second's scale" in r.notes[0]


@pytest.mark.parametrize("text", [
    "₹5.25 to ₹185.10 K", "US$5.25 - US$185.10 million", "US$1 to US$10.1 bn",
    "between €5 and €185 million",
])
def test_ends_far_apart_with_a_currency_each_are_unclear(text):
    with pytest.raises(AmbiguousAmount, match="written out in full"):
        parse_amount(text)


@pytest.mark.parametrize("text, low", [
    ("₹5.25 to 185.10 K", 5_250), ("US$0 to US$2,850 million", 0), ("US$5K to US$185K", 5_000),
])
def test_a_range_that_leaves_no_doubt_has_no_note(text, low):
    r = parse_amount(text)
    assert (r.low, r.confidence, r.notes) == (low, 1.0, ())


def test_a_range_has_no_single_value():
    r = parse_amount("₹50-60k")
    assert (r.low, r.high, r.is_range) == (50_000, 60_000, True)
    for use in (lambda: r.value, lambda: -r, lambda: r.to("lakh")):
        with pytest.raises(RangeNotSupported):
            use()


@pytest.mark.parametrize("make", [
    lambda: Amount.of(5.0), lambda: Amount.of(D("NaN")), lambda: Amount.of(D("Infinity")),
    lambda: Amount.of(True), lambda: Amount(D(2), D(1)), lambda: Amount.of(5, basis="nett"),
    lambda: Amount.of(5, "USD", kind="percent"),
    lambda: Amount(D(1), D(1), currency="USD", currency_options=("USD", "SGD")),
])
def test_impossible_amounts_cannot_be_made(make):
    with pytest.raises((TypeError, ValueError)):
        make()


def test_amounts_are_values():
    a = parse_amount("₹5.2 Cr")
    assert pickle.loads(pickle.dumps(a)) == a
    with pytest.raises(AttributeError):
        a.low = D(1)
    assert a.kind is Kind.AMOUNT


def test_amounts_and_scales_are_dataclasses():
    a = parse_amount("~€5.25 million net")
    changed = dataclasses.replace(a, currency="USD", notes=("checked",))
    assert (changed.value, changed.currency, changed.notes) == (5_250_000, "USD", ("checked",))
    assert (changed.basis, changed.approximate, changed.text) == (a.basis, True, a.text)
    assert dataclasses.asdict(a)["quantum"] == 10_000 and copy.deepcopy(a) == copy.copy(a) == a
    assert repr(a).startswith("Amount(low=Decimal('5250000'), high=Decimal('5250000'), kind=<Kind")
    assert eval(repr(Scale(1000, "EUR"))) == Scale(1000, "EUR") == pickle.loads(
        pickle.dumps(Scale(1000, "EUR"))
    )
    assert dataclasses.replace(Scale(1000), multiplier=10**6).places == 6
    assert len({Scale(1000), Scale(1000, text="(in thousands)"), a, a}) == 2
    match a:
        case Amount(low=low, currency="EUR"):
            assert low == 5_250_000


def test_signs_and_formatting_ignore_the_callers_precision():
    digits = "1" + "23456789" * 5
    with localcontext() as context:
        context.prec = 3
        for amount in (parse_amount(f"({digits})"), -parse_amount(digits)):
            assert str(amount.value) == f"-{digits}"
            assert str(abs(amount).value) == digits
            assert parse_amount(str(amount)) == amount
        assert str(total([parse_amount("12345"), parse_amount("1")]).value) == "12346"


def test_currencies_are_checked():
    assert Amount.of(5, "inr") == Amount.of(5, "INR")
    assert Scale(1000, "eur").currency == "EUR"
    for make in (lambda: Amount.of(5, "banana"), lambda: Scale(1, "XYZ"),
                 lambda: Amount(1, 1, currency_options=("USD", "nope"))):
        with pytest.raises(ValueError, match="unknown currency"):
            make()


def test_the_basis_is_written():
    net = parse_amount("€5 million net")
    assert str(net) == "€5 million net" and parse_amount(str(net)) == net


def test_warnings_point_at_the_caller():
    a, b = parse_amount("₹5"), parse_amount("5")
    for combine in (lambda: a + b, lambda: a < b, lambda: total([a, b]), lambda: sum([a, b])):
        with pytest.warns(UnspecifiedWarning) as caught:
            combine()
        assert caught[0].filename == __file__
