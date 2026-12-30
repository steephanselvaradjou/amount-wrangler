from decimal import Decimal as D, localcontext

from hypothesis import example, given, strategies as st

from amount_wrangler import Amount, AmountError, detect_scale, format_amount, parse_amount

numbers = st.decimals(
    min_value=D(-(10**17)), max_value=D(10**17), places=3, allow_nan=False, allow_infinity=False
).map(lambda n: n if n else D(0))
currencies = st.sampled_from(["INR", "USD", "EUR", "GBP", "SGD", "JPY"])
styles = st.sampled_from(["indian", "international"])
pieces = st.lists(st.sampled_from(
    ["₹", "$", "US$", "€", "Rs.", "INR", "USD", "5", "1.234", "1,00,000", "50", ".", ",", "-", "–",
     "(", ")", "~", "approx", "%", "bps", "Cr", "crore", "L", "lakh", "M", "million", "k", " ",
     "to", "between", "and", "net", "/-", "+", "'000", "in", "except", "per share", "unless",
     "T", "000", "excluding", "GST", "Mio.", "R$", "x 1000", "1 234", "'"]
), max_size=9).map("".join)


@given(numbers, currencies, styles)
def test_what_is_written_reads_back_the_same(number, currency, style):
    amount = Amount.of(number, currency)
    assert parse_amount(format_amount(amount, style)) == amount


@given(numbers, st.integers(0, 40), st.integers(1, 12), st.sampled_from(["net", "gross"]))
def test_the_callers_precision_changes_nothing(number, zeros, precision, basis):
    amount = Amount.of(D(f"{number:f}".replace(".", "") + "0" * zeros + "7"), "EUR", basis)
    with localcontext() as context:
        context.prec = precision
        assert parse_amount(str(amount)) == amount
        assert (-amount).value.as_tuple().digits == amount.value.as_tuple().digits
        back = -amount
        assert -back == amount and abs(amount).value.copy_abs() == abs(amount).value


@given(numbers, numbers, currencies, styles)
def test_ranges_read_back_the_same(a, b, currency, style):
    low, high = sorted((abs(a), abs(b)))
    if low == high:
        return
    amount = Amount(low, high, currency=currency)
    assert parse_amount(format_amount(amount, style)) == amount


@given(numbers, styles, st.integers(0, 4))
def test_rounding_is_marked(number, style, digits):
    amount = Amount.of(number, "INR")
    back = parse_amount(format_amount(amount, style, digits=digits))
    assert back.approximate == (back.value != number)


@given(numbers, st.sampled_from(["thousand", "lakh", "million", "crore", "billion", "lakh crore"]))
def test_to_and_back_is_exact(number, scale):
    counted = Amount.of(number, "INR").to(scale)
    if counted >= 0:
        assert parse_amount(f"₹{counted:f} {scale}").value == number


@given(numbers, numbers, numbers)
def test_adding_is_exact_in_any_order(a, b, c):
    x, y, z = (Amount.of(n, "INR") for n in (a, b, c))
    assert (x + y) + z == x + (y + z) == z + y + x
    assert (x + y) - y == x


@given(st.one_of(st.text(max_size=40), pieces))
@example("(")
@example("~")
def test_any_text_gives_an_answer_or_a_reason(text):
    for read in (parse_amount, detect_scale):
        try:
            read(text)
        except AmountError as exc:
            assert str(exc)


@given(pieces, pieces)
def test_any_header_gives_an_answer_or_a_reason(text, header):
    try:
        parse_amount(text, scale=header, label=header)
    except AmountError as exc:
        assert str(exc)
