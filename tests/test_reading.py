"""Settings, notes, diagnose, and inputs found by probing after both case files were written."""

from decimal import Decimal as D
from time import perf_counter

import pytest

from amount_wrangler import (
    AmbiguousAmount,
    AmountError,
    Basis,
    BasisMismatch,
    CurrencyMismatch,
    NotAnAmount,
    Scale,
    detect_scale,
    diagnose,
    parse_amount,
)


def places(header):
    scale = detect_scale(header)
    return None if scale is None else scale.places


@pytest.mark.parametrize(("header", "want"), [
    ("₹ in Crs", 7), ("Rs. Crs", 7), ("INR mio", 6), ("INR (Cr)", 7), ("USD - millions", 6),
    ("k€", 3), ("m€", 6), ("mUSD", 6), ("USDbn", 9), ("₹ in hundreds", 2), ("₹ in units", 0),
    ("In Hundred Thousands", 5), ("₹ in hundred crore", 9), ("Revenue\n(₹ in\ncrore)", 7),
    ("Cost per million tokens ($)", 0), ("Sales (₹) in FY25", 0), ("(Rs. only)", 0),
    ("above ₹10 lakh", None), ("Form 10-K", None), ("Dr/Cr", None), ("Grade B", None), ("", None),
    ("Total (B)", None), ("Revenue 2000", None), ("10 lakh", None),
])
def test_headers_found_by_probing(header, want):
    assert places(header) == want


@pytest.mark.parametrize("header", [
    "₹ 100 crore", "(₹ in ten lakhs)", "Rs/Lakhs", "₹/million", "T£", "t£", "₹ in lkhs",
    "(₹ Lkhs)", "Revenue (Cr)", "Revenue (M)", "Volume in L", "Length in m", "Cr", "M",
    "₹ in crore / USD in million", "₹ in crore and lakh",
])
def test_a_unit_that_is_not_understood_is_never_taken_as_none(header):
    with pytest.raises(AmbiguousAmount):
        detect_scale(header)


@pytest.mark.parametrize("header", [
    "(₹ in crore, unless otherwise stated, except per share data)",
    "(₹ in crore, except per share data, unless otherwise stated)",
    "(₹ in crore, except share and per share data)", "(₹ in crore except EPS)",
    "All amounts, except per share data, in ₹ crore", "(except per share data, ₹ in crore)",
    "₹ in crore (except for per share amounts)", "₹ in crore, other than EPS",
])
def test_per_share_rows_are_left_out(header):
    assert detect_scale(header).apply("42.18", label="Basic EPS").value == D("42.18")
    assert detect_scale(header).apply("42.18", label="Revenue").value == 421_800_000
    unlabelled = detect_scale(header).apply("42.18")
    assert unlabelled.confidence < 1 and "label=" in unlabelled.notes[0]


HEADER = "(₹ in thousands, except share, ratios and per share data)"


@pytest.mark.parametrize(("label", "value", "currency"), [
    ("Shares outstanding", 42, None), ("Number of shares", 42, None),
    ("Weighted average shares", 42, None), ("Current ratio", 42, None),
    ("Dividend per equity share", 42, "INR"), ("Equity share capital", 42_000, "INR"),
    ("Proceeds from issue of shares", 42_000, "INR"), ("Share-based compensation", 42_000, "INR"),
    ("Share of profit of associates", 42_000, "INR"), ("Net income", 42_000, "INR"),
])
def test_which_rows_a_header_covers(label, value, currency):
    amount = detect_scale(HEADER).apply("42", label=label)
    assert (amount.value, amount.currency) == (value, currency)


@pytest.mark.parametrize("label", ["Treasury shares", "Diluted", "Basic", "- Basic and diluted"])
def test_a_row_that_could_be_either_is_unclear(label):
    assert diagnose("42", scale=HEADER, label=label).status == "unclear"


def test_labels_written_other_ways():
    assert parse_amount("42.18", scale=HEADER, label="Earnings/share").value == D("42.18")
    assert parse_amount("42", scale=HEADER, label=" ").confidence < 1


def test_a_row_that_is_not_money_matters_only_when_the_header_is_needed():
    lakhs = detect_scale("Amount in (Lakhs)")
    assert lakhs.apply("21.4%", label="Tax rate (%)").value == D("21.4")
    assert lakhs.apply("₹45 crore", label="Number of deals").value == 450_000_000
    for label in ("Tax rate (%)", "Number of employees", "Debt equity ratio"):
        with pytest.raises(AmbiguousAmount):
            lakhs.apply("21", label=label)


def test_an_amount_written_in_full_is_not_scaled():
    assert diagnose("₹5,00,000/-", scale="(₹ in crore)").status == "unclear"
    assert parse_amount("₹5,00,000/-", scale="Amount (₹)").value == 500_000


def test_scale():
    assert detect_scale("Revenue (₹ in crore)") == Scale(10_000_000, currency="INR")
    crore = Scale(10_000_000, "INR")
    assert crore.apply(5).value == crore.apply(D("5.0")).value == 50_000_000
    with pytest.raises(TypeError):
        crore.apply(5.2)
    for wrong in (0, 2, 20, 101, -10, 10.0, True):
        with pytest.raises(ValueError, match="multiplier"):
            Scale(wrong)
    with pytest.raises(TypeError):
        detect_scale(None)


def test_header_and_cell_disagree():
    with pytest.raises(CurrencyMismatch):
        parse_amount("$5.2", scale="₹ in crore")
    own = parse_amount("45 lakh", scale="₹ in crore")
    assert own.value == 4_500_000 and "own scale" in own.notes[0]
    with pytest.raises(AmbiguousAmount, match="leave it out"):
        parse_amount("5", scale="Revenue")
    assert parse_amount("5 million", scale="Revenue").value == 5_000_000


def test_settings_settle_what_is_unclear():
    assert parse_amount("1.234", decimal_mark=".").value == D("1.234")
    assert parse_amount("1.234", decimal_mark=",").value == 1234
    assert parse_amount("12,50", decimal_mark=",").value == D("12.5")
    with pytest.raises(NotAnAmount):
        parse_amount("12,50", decimal_mark=".")
    statement = "₹1,23,456.00 Cr"
    assert parse_amount(statement, cr="credit").value == 123_456
    assert parse_amount(statement, cr="crore").value == 1_234_560_000_000
    assert parse_amount("$5", default_currency="sgd").currency == "SGD"


@pytest.mark.parametrize("settings", [
    {"decimal_mark": ";"}, {"cr": "cradle"}, {"default_currency": "XXX"}, {"basis": "nett"},
])
def test_wrong_settings_raise_even_from_diagnose(settings):
    for read in (parse_amount, diagnose):
        with pytest.raises(ValueError) as caught:
            read("5", **settings)
        assert not isinstance(caught.value, AmountError)


def test_basis_is_declared_or_written():
    assert parse_amount("₹5 Cr").basis is Basis.UNSPECIFIED
    for text in ("₹5 Cr net", "net ₹5 Cr", "₹5 Cr (net)"):
        assert parse_amount(text).basis is Basis.NET
    with pytest.raises(BasisMismatch):
        parse_amount("₹5 Cr net", basis="gross")
    with pytest.raises(NotAnAmount):  # net of what is not read, so nothing is
        parse_amount("₹5 Cr net of GST")


@pytest.mark.parametrize("text", [
    "₹5.2 Cr,", "5 Cr!", "1,200-", "5 % p.a.", "1/2 crore", "5 crore plus", "1'00", "0x10",
    "NZ$5 AUD", "5 million crore", "5 K Cr", "₹5₹", "5" * 201, "(" * 200, "5 lakh and", "5 pp",
])
def test_unread_text_is_never_skipped(text):
    with pytest.raises(AmountError):
        parse_amount(text)


def test_diagnose():
    fine = diagnose("₹5.2 Cr")
    assert fine.status == "ok" and fine.amount.value == 52_000_000
    unclear = diagnose("5L")
    assert unclear.status == "unclear" and unclear.readings == ("500000", "5 litres")
    assert "litres" in str(unclear)
    assert diagnose("abc").status == "refused"
    dollars = diagnose("$100")
    assert dollars.status == "assumed" and dollars.amount.confidence == 0.5
    assert "SGD" in dollars.notes[0]
    assert diagnose("500.00 Cr").amount.confidence == 0.8
    for value in (None, 5, 5.2, b"5"):
        with pytest.raises(TypeError):
            diagnose(value)


def test_a_row_that_may_not_be_money_gets_a_note():
    header = detect_scale("($ in millions)")
    assert header.apply("5", label="Revenue").notes == header.apply("5").notes
    odd = header.apply("5", label="Bluebirds")
    assert odd.value == 5_000_000 and "'Bluebirds' was taken to be" in odd.notes[0]
    assert not any("taken to be" in n for n in header.apply("5 billion", label="Bluebirds").notes)


def test_taxes_left_out_describe_every_row():
    assert parse_amount("5", scale="Revenue excluding GST (₹ in crore)").confidence == 1
    assert "label=" in parse_amount("5", scale="₹ in crore, except per share data").notes[0]


def test_a_scale_only_in_what_is_left_out_raises():
    with pytest.raises(AmbiguousAmount, match="left out"):
        detect_scale("Revenue excluding GST ₹ crore")


def test_settings_reach_a_cell_under_a_header():
    header = detect_scale("in Mio. €")
    assert header.apply("1.234", decimal_mark=",").value == 1_234_000_000
    assert header.apply("1.234", decimal_mark=".").value == 1_234_000
    assert detect_scale("(₹)").apply("1,23,456.00 Cr", cr="credit").value == 123_456
    # A number has no doubt about its dot.
    assert Scale(1).apply(D("1.234")).value == D("1.234")
    assert header.apply(D("1.234")).value == 1_234_000


@pytest.mark.parametrize("mark", [".", ","])
def test_a_decimal_mark_settles_a_space(mark):
    assert parse_amount("12 500", decimal_mark=mark).value == 12_500
    assert parse_amount(f"12 500{mark}5", decimal_mark=mark).value == D("12500.5")
    with pytest.raises(AmountError):
        parse_amount("12 500,5" if mark == "." else "12 500.5", decimal_mark=mark)
    assert parse_amount("12\u202f500").value == 12_500


def test_the_longest_allowed_text_is_not_slow():
    under = "(₹ in crore, except share data)"
    start = perf_counter()
    for word in ("except ", "excluding GST (", "shares ", "per a ", "₹ in ", "00,", "x 1000 ", " "):
        for text, header, label in (("5", (word * 2000)[:2000], None), ("5", under, word * 50),
                                    ((word * 200)[:200], None, None)):
            diagnose(text, scale=header, label=label)
    # About a third of a second; what this looks for would take minutes.
    assert perf_counter() - start < 20


def test_long_text_is_refused_quickly():
    header = detect_scale("(₹ in crore, except share data)")
    for word in ("shares ", "weighted ", "per a ", "net of ", "(", "days "):
        with pytest.raises(AmbiguousAmount, match="too long"):
            header.apply("5", label=word * 10_000)
        with pytest.raises(AmbiguousAmount, match="too long"):
            detect_scale(word * 10_000)


@pytest.mark.parametrize(("text", "low", "currency"), [
    ("TEUR 478", 478_000, "EUR"), ("T€ 450", 450_000, "EUR"), ("k€ 5", 5_000, "EUR"),
    ("TCHF 5", 5_000, "CHF"), ("MEUR 5", 5_000_000, "EUR"), ("Mio. EUR 5,3", 5_300_000, "EUR"),
    ("EUR Mrd. 5", 5 * 10**9, "EUR"), ("€m 5", 5_000_000, "EUR"), ("USDm 5.2", 5_200_000, "USD"),
    ("US$ million 5", 5_000_000, "USD"), ("MSEK 5", 5_000_000, "SEK"), ("tkr 5", 5_000, None),
    ("₹ Cr 5", 5 * 10**7, "INR"), ("TEUR (5)", -5_000, "EUR"), ("TEUR -5", -5_000, "EUR"),
    ("about TEUR 5", 5_000, "EUR"), ("TEUR 5-7", 5_000, "EUR"), ("5 MEUR", 5_000_000, "EUR"),
    ("5 MSEK", 5_000_000, "SEK"), ("5 KUSD", 5_000, "USD"),
])
def test_a_unit_may_stand_before_its_number(text, low, currency):
    amount = parse_amount(text)
    assert (amount.low, amount.currency) == (low, currency)


@pytest.mark.parametrize("text", [
    "TEUR 4.212", "MEUR 1.234", "TUSD 5", "TEUR 5 Mio", "EUR 153,2 MEUR", "million 5", "Cr 5",
])
def test_a_unit_before_its_number_that_is_unclear(text):
    with pytest.raises(AmountError):
        parse_amount(text)


def test_a_german_unit_before_a_german_number():
    assert parse_amount("TEUR 4.212", decimal_mark=",").value == 4_212_000
