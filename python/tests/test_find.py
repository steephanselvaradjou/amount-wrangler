"""Amounts inside a longer text."""

import time

import pytest
import run
from hypothesis import given, strategies as st

from amount_wrangler import AmountError, Kind, Scale, diagnose, find_amounts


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


@pytest.mark.parametrize("text, want", [
    ("T€ 450 und TEUR 478 und 146 TEuro", ["450000 EUR", "478000 EUR", "146000 EUR"]),
    ("im Jahr 2025 T€ 450", ["450000 EUR"]),
    ("per 31.12.2024 TEUR 547", ["547000 EUR"]),
    ("2024 EUR Mio. 450", ["450000000 EUR"]),
    ("Mio. EUR 5,3 nach 6,1 Mio. EUR 2024", ["5300000 EUR", "6100000 EUR"]),
    ("TEUR 4.212", ["unclear"]),
    ("TEUR -5, TEUR (12), -TEUR 7", ["-5000 EUR", "-12000 EUR", "-7000 EUR"]),
    ("TEUR 5-7", ["5000..7000 EUR"]),
    ("TEUR 478\nTEUR 5", ["478000 EUR", "5000 EUR"]),
    ("up from SEKm 5 to MSEK 7", ["5000000 SEK", "7000000 SEK"]),
    ("USDm 5.2, €m 5 and US$ million 7", ["5200000 USD", "5000000 EUR", "7000000 USD"]),
    ("TUSD 5", ["refused"]),
    ("the saw mill $5 million grant", ["5000000 ?"]),
    ("1 million $5 notes", ["1000000 -", "5 ?"]),
    ("5 million EUR 2024", ["5000000 EUR"]),
    ("ATEUR 5", []),
    ("(Vorjahr:186 Mio. Euro)", ["186000000 EUR"]),
    ("1 Milliarde Euro", ["1000000000 EUR"]),
])
def test_a_unit_before_its_number(text, want):
    assert [spell(f) for f in find_amounts(text)] == want


@pytest.mark.parametrize("text, want", [
    ("fell by $381, $356 and $301 million", ["381000000 ?", "356000000 ?", "301000000 ?"]),
    ("€5, €6, or €7bn", ["5000000000 EUR", "6000000000 EUR", "7000000000 EUR"]),
    ("losses of $(12) and $(37) million", ["-12000000 ?", "-37000000 ?"]),
    ("$0 and $7 million", ["0 ?", "7000000 ?"]),
    ("$434 and $1.2 billion", ["unclear", "1200000000 ?"]),
    ("$434; $1.2 billion", ["434 ?", "1200000000 ?"]),
    ("€1.25 and 5% of €7 million", ["1.25 EUR", "5 %", "7000000 EUR"]),
    ("about €5 and €7 million", ["5000000 EUR ~", "7000000 EUR"]),
])
def test_a_list_shares_the_scale_at_its_end(text, want):
    assert [spell(f) for f in find_amounts(text)] == want


@pytest.mark.parametrize("text, want", [
    ("was $5 million.The board", ["5000000 ?"]), ("was $5 million.1 Next", ["5000000 ?"]),
    ("was €5 million2 and", ["5000000 EUR"]), ("EUR 464 Mrd.6, vor", ["464000000000 EUR"]),
    ("EUR 5 Mrd.ausgewiesen", ["5000000000 EUR"]), ("5 million.USD", ["5000000 USD"]),
    ("€5 bn2 for", ["5000000000 EUR"]), ("was €5 millionThe board", ["refused"]),
    ("5 Mio.EUR", ["5000000 EUR"]), ("Rule 10b.5-1", []),
])
def test_a_lost_space_or_a_footnote_does_not_lose_the_scale(text, want):
    assert [spell(f) for f in find_amounts(text)] == want


@pytest.mark.parametrize("text, want", [
    ("bis Euro 1.000,00) werden", ["1000.00 EUR"]), ("von Euro 5 Mio.", ["5000000 EUR"]),
    ("a fee of Euro 500 each", ["500 EUR"]), ("Euro 2,5 Milliarden", ["2500000000 EUR"]),
    ("Euro 6 engines", []), ("at Euro 2024 in Berlin", []), ("Euro 5.0 trucks", []),
])
def test_the_word_euro_before_a_number(text, want):
    assert [spell(f) for f in find_amounts(text)] == want


def test_a_currency_after_a_scale_does_not_go_to_the_next_number():
    text = "Notes due 2035 (1.5B Euro 1.1090) and 2 billion EUR 1.0651"
    assert [f.text for f in find_amounts(text)] == ["1.5B Euro", "2 billion EUR"]
    assert [f.text for f in find_amounts("in 2025 USD 5 million")] == ["USD 5 million"]


@pytest.mark.parametrize("text, basis", [
    ("$5 million net", "net"), ("$5 million (net)", "net"), ("$5 million, net of tax", "net"),
    ("We paid $5 million gross.", "gross"), ("$5 million net in 2025", "net"),
    ("(net $5 million)", "net"), ("Net: $5 million", "net"), ("EUR 5 Mio. brutto bzw.", "gross"),
    ("a $5 million net loss", "unspecified"), ("$5 million gross profit", "unspecified"),
    ("a $5 million net-zero fund", "unspecified"), ("likely to net $5 million", "unspecified"),
    ("fees, net of $5 million", "unspecified"), ("the internet $5 million", "unspecified"),
])
def test_gross_or_net_beside_an_amount(text, basis):
    [found] = find_amounts(text)
    assert found.amount.basis == basis and "net" not in found.text.lower()


def test_gross_and_net_in_one_text_and_against_the_setting():
    text = "It is $5 million gross and $4 million net."
    assert [f.amount.basis.value for f in find_amounts(text)] == ["gross", "net"]
    assert [f.reading.status for f in find_amounts(text, basis="net")] == ["refused", "assumed"]


@pytest.mark.parametrize("year", ["2025/26", "2025|26", "2025-26", "2025–26"])
def test_the_end_of_a_year_does_not_join_the_amount(year):
    for amount in ("235,5 Mio. €", "EUR 235,5 Mio.", "235,5 Mio. EUR"):
        text = f"in {year} {amount}"
        found = find_amounts(text, decimal_mark=",")
        assert [spell(f) for f in found if f.amount] == ["235500000 EUR"], text


def test_a_scale_from_a_list_is_noted():
    first, last = find_amounts("€5 and €7 million")
    assert "end of the list" in first.amount.notes[0] and first.amount.confidence == 0.8
    assert last.amount.notes == ()


@pytest.mark.parametrize("text, want", [
    ("cash of $510, about $25 of it", ["510000000 USD", "25000000 USD ~"]),
    ("$510-$620, or ($37)", ["510000000..620000000 USD", "37000000 USD"]),
    ("$373 per annum", ["373000000 USD"]),
    ("$2 billion, 5 million and 12%", ["2000000000 USD", "5000000 USD", "12 %"]),
    ("$1 par value, $25,000 per share, $1.25", ["1 USD", "25000 USD", "1.25 USD"]),
    ("$0 of $55,582,452,531", ["0 USD", "55582452531 USD"]),
    ("a fee of $444,627", ["unclear"]),
    ("a par value of $100", ["unclear"]),
    ("each $1,000 principal amount", ["unclear"]),
    ("€30", ["refused"]),
    ("$381 and $402 million", ["381000000 USD", "402000000 USD"]),
])
def test_the_unit_of_the_text(text, want):
    found = find_amounts(text, scale="(US$ in millions)")
    assert [spell(f) for f in found] == want
    for f in found:  # whatever depends on the unit says so
        changed = f.amount and f.amount != find_amounts(f.text, default_currency="USD")[0].amount
        assert not changed or f.amount.notes


def test_the_unit_of_the_text_in_other_currencies():
    yen, = find_amounts("sales of ¥1,234,567", scale="(in millions of yen)")
    assert spell(yen) == "1234567000000 JPY"
    billions, = find_amounts("sales of $1.25", scale="(US$ in billions)")
    assert spell(billions) == "unclear"
    dollars, = find_amounts("sales of $510", scale=Scale(1, "USD"))
    assert (spell(dollars), dollars.amount.notes) == ("510 USD", ())
    given, = find_amounts("sales of $510", scale="($ in millions)", default_currency="CAD")
    assert spell(given) == "510000000 CAD"


def test_plain_numbers_do_not_take_the_unit():
    found = find_amounts("510 staff", scale="(US$ in millions)", plain_numbers=True)
    assert found[0].amount.low == 510


@pytest.mark.parametrize("text, noted", [
    ("(in millions): €685", True), ("dollars in thousands. Cash was €685", True),
    ("in millions of dollars: €685", True), ("€685 for toys in millions of homes", False),
    ("€685", False), ("in millions, except €2.75", False), ("in millions, €1 per share", False),
])
def test_a_text_that_states_its_unit_gets_a_note(text, noted):
    amount = find_amounts(text)[0].amount
    assert any("pass scale" in n for n in amount.notes) is noted
    assert amount.low < 1000


@pytest.mark.parametrize("scale, error", [
    ("hello", ValueError), ("(in zillions)", AmountError), (6, TypeError),
])
def test_a_scale_that_cannot_be_used(scale, error):
    with pytest.raises(error):
        find_amounts("$5", scale=scale)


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
        dashed = got.low == -alone.low and "dash_before" in [n.code for n in got.notes]
        assert same or bracketed or dashed, case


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
    for unit in (" ", "1", ",", "1,", "1 000 ", "$5-", "one ", "5 to ", "between 5 ", "(5) ", "\n",
                 "$5, ", "$5 and $6m, ", "per share "):
        started = time.process_time()
        find_amounts(unit * (12_000 // len(unit)), scale="(US$ in millions)")
        assert time.process_time() - started < 10, unit
