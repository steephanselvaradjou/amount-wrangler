"""Notes and errors have codes for programs, which are the same in every language."""

import copy
import dataclasses
import pickle
from decimal import Decimal

import pytest

import amount_wrangler as aw
from amount_wrangler import Amount, Note, agrees, check_text, diagnose, find_amounts, parse_amount


def codes(notes):
    return [note.code for note in notes]


def test_a_note_is_text_with_a_code():
    note, = parse_amount("$5 million").notes
    assert isinstance(note, str) and note.startswith("the currency is open")
    assert note.code == "open_currency"
    assert type(str(note)) is str and note == str(note) and hash(note) == hash(str(note))
    assert repr(note) == repr(str(note))


def test_every_function_that_gives_notes_gives_their_codes():
    assert codes(diagnose("$5 million").notes) == ["open_currency"]
    assert codes(agrees("US$1 billion", "US$1,343.1 million").notes) == ["rounding"]
    assert codes(find_amounts("over €5 million")[0].reading.notes) == ["limit"]
    assert codes(check_text("It paid €7 million.", ["€5 million"])[0].notes) == ["missing"]
    with pytest.warns(aw.UnspecifiedWarning):
        added = parse_amount("€5 million net") + parse_amount("€5 million")
    assert codes(added.notes) == ["basis_assumed"]


def test_a_column_has_them_too():
    pd = pytest.importorskip("pandas")
    from amount_wrangler.pandas import read_column

    result = read_column(pd.Series(["1", "-"], name="Revenue"), "(US$ in millions)")
    assert codes(result.notes) == ["left_empty"]


@pytest.mark.parametrize("again", [
    copy.copy, copy.deepcopy, lambda a: pickle.loads(pickle.dumps(a)),
    lambda a: dataclasses.replace(a, text="another"),
    lambda a: Amount(a.low, a.high, notes=a.notes),
])
def test_a_code_is_kept(again):
    amount = parse_amount("$5 million")
    assert codes(again(amount).notes) == ["open_currency"]
    assert again(amount).notes == amount.notes


def test_a_note_of_the_callers_own():
    amount = Amount(parse_amount("5").low, parse_amount("5").low, notes=("checked by hand",))
    assert amount.notes == ("checked by hand",) and codes(amount.notes) == ["other"]
    assert Note("checked by hand").code == "other"


@pytest.mark.parametrize("call, code", [
    (lambda: parse_amount("n/a"), "not_an_amount"),
    (lambda: parse_amount("5m"), "ambiguous"),
    (lambda: parse_amount("€5") + parse_amount("£5"), "currency_mismatch"),
    (lambda: parse_amount("€5 net") + parse_amount("€5 gross"), "basis_mismatch"),
    (lambda: parse_amount("€5") + parse_amount("5%"), "kind_mismatch"),
    (lambda: parse_amount("€5") + 5, "kind_mismatch"),
    (lambda: parse_amount("€5-6") + parse_amount("€5"), "range_not_supported"),
    (lambda: Amount.of(Decimal("1e9999")) + Amount.of(1), "too_far_apart"),
])
def test_an_error_has_a_code(call, code):
    with pytest.raises(aw.AmountError) as raised:
        call()
    assert raised.value.code == code
