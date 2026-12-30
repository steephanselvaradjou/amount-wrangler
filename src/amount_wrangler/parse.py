"""One string holding one amount, to an :class:`Amount` or a reason why not.

The text becomes tokens; what wraps the amount (approximate, gross or net, a sign, currency
marks) is peeled off the ends, and whatever is left has to be numbers with scales. Anything
unread is a refusal, never skipped: a skipped word is how "5 million units" becomes money.
"""

from __future__ import annotations

import re
from collections.abc import Iterable
from dataclasses import dataclass, field, replace
from decimal import Decimal
from functools import lru_cache
from typing import NamedTuple

from .header import continental, detect_scale
from .languages import unit_in_english
from .numbers import Number, join_groups, read_number
from .rows import ASSUMED_MONEY, covers, names_money, only_taxes, row_scale
from .types import (
    AmbiguousAmount,
    Amount,
    AmountError,
    Basis,
    BasisMismatch,
    CurrencyMismatch,
    Kind,
    NotAnAmount,
    Scale,
    currencies,
    exact_add,
    narrow,
    shift,
)
from .vocab import (
    CONTINENTAL,
    MARKS,
    SCALE_LETTERS,
    SCALE_WORDS,
    UNIT_LETTERS,
    currency_code,
    currency_of,
    stacked,
    tidy,
    unit_after,
)

__all__ = ["parse_amount", "diagnose", "Diagnostic"]

_MAX_LENGTH = 200
_MAX_LABEL = 500
_TOKEN = re.compile(
    rf"(?P<cur>{MARKS})"
    r"|(?P<num>\.?[0-9][0-9.,]*)"
    r"|(?P<word>[A-Za-z]+\.?)"
    r"|(?P<sym>/-|/=|[%()+~<>,-])"
    r"|(?P<space>\s+)"
    r"|(?P<bad>.)",
    re.DOTALL,
)
#: "506 -645" may be two columns of a table, "506 - 645" and "506-645" are ranges.
_TWO_NUMBERS = re.compile(r"[0-9]\s+-[0-9]")
_NORDIC = re.compile(r"(?:\b|[0-9])(?:NOK|SEK|DKK|ISK|kr)(?![A-Za-z])", re.IGNORECASE)
_APPROXIMATE = {
    "approx", "approximately", "about", "around", "roughly", "nearly", "almost", "circa", "ca",
    "~",
}
_ONE_SIDED = {
    "over", "above", "under", "below", "more", "less", "least", "most", "upto", "up", "exceeding",
    "min", "max", "minimum", "maximum", "within", "beyond", "<", ">",
}
_PERCENT = {"%": 0, "percent": 0, "pct": 0, "bps": -2, "bp": -2}


class _Token(NamedTuple):
    kind: str
    text: str
    word: str


@dataclass(slots=True)
class _Side:
    """One end of a range, or the whole amount."""

    numbers: list[str]
    scales: list[list[_Token]]
    negative: bool
    #: Currencies its marks allow; empty if it has none.
    options: tuple[str, ...]
    percent: int | None


@dataclass(slots=True)
class _Context:
    scale: Scale | None
    default_currency: str | None
    decimal_mark: str | None
    cr: str | None
    #: Set when the header states no scale, or may not cover this row. It matters only if the
    #: header is needed: a cell with its own scale or a percent sign is clear without it.
    header_unclear: AmbiguousAmount | None = None
    #: What to say if the header's scale is used.
    row_note: str = ""
    #: The header's scale is written as in "Mio. €", so its figures may be too.
    continental: bool = False
    notes: list[tuple[str, float]] = field(default_factory=list)

    def note(self, text: str, confidence: float = 0.8) -> None:
        if (text, confidence) not in self.notes:
            self.notes.append((text, confidence))


def parse_amount(
    text: str,
    *,
    scale: Scale | str | None = None,
    label: str | None = None,
    basis: Basis | str | None = None,
    default_currency: str | None = None,
    decimal_mark: str | None = None,
    cr: str | None = None,
) -> Amount:
    """Read one amount, exactly.

    ``scale``: the table header it sits under, as text or from :func:`detect_scale`.
    ``label``: the row's name, for headers with exceptions such as "except per share data".
    ``basis``: "gross" or "net", when you know it.
    ``default_currency``: the currency when none is written, or when the mark (``$``,
    ``¥``, ``Rs``) could be it.
    ``decimal_mark``: "." or ",", which settles ``1.234`` and ``12,50``.
    ``cr``: "crore" or "credit", which settles a ``Cr`` that could be either.

    Raises :class:`AmbiguousAmount` when the text has two readings, :class:`NotAnAmount` when
    it has none, and :class:`CurrencyMismatch` when it contradicts its header.
    """
    settings = (scale, label, basis, default_currency, decimal_mark, cr)
    form = _form(text, settings)
    if form is None:
        return _parse(text, *settings)
    key, digits, match = form
    try:
        known = _FORMS.get(key)
    except TypeError:  # a setting of the wrong type, for the rules to refuse
        return _parse(text, *settings)
    if known is not None:
        return _filled(known, digits, text)
    amount = _parse(text, *settings)
    _remember(key, digits, match, amount)
    return amount


def _parse(
    text: str, scale: Scale | str | None, label: str | None, basis: Basis | str | None,
    default_currency: str | None, decimal_mark: str | None, cr: str | None,
) -> Amount:
    if not isinstance(text, str):
        raise TypeError(
            f"parse_amount reads text, not {type(text).__name__}: use Amount.of() for a number"
        )
    if decimal_mark not in (None, ".", ","):
        raise ValueError(f'decimal_mark must be "." or ",", got {decimal_mark!r}')
    if cr not in (None, "crore", "credit"):
        raise ValueError(f'cr must be "crore" or "credit", got {cr!r}')
    if default_currency is not None:
        default_currency = currency_code(default_currency)
    declared = Basis(basis) if basis is not None else Basis.UNSPECIFIED

    context = _Context(None, default_currency, decimal_mark, cr)
    if isinstance(scale, str):
        found = _header(scale)
        if found is None:
            context.header_unclear = AmbiguousAmount(
                f"the header {scale!r} states no scale or currency: leave it out if the numbers "
                "are written in full"
            )
        scale = found
    if label is not None and len(label) > _MAX_LABEL:
        raise AmbiguousAmount(f"the label is too long for one row's name ({len(label)} characters)")
    if scale is not None:
        context.continental = continental(scale.text)
        context.scale = _for_row(scale, label, context)

    amount = _read(text, context)
    if amount.basis is not Basis.UNSPECIFIED and declared not in (
        Basis.UNSPECIFIED, amount.basis
    ):
        raise BasisMismatch(f"{text!r} says {amount.basis.value}, not {declared.value}")
    if declared is not Basis.UNSPECIFIED:
        _finish(amount, basis=declared)
    return _finish(
        amount, text=text, notes=tuple(n for n, _ in context.notes),
        confidence=min((c for _, c in context.notes), default=1.0),
    )


@lru_cache(maxsize=256)
def _header(text: str) -> Scale | None:
    """A column's header is the same for every cell in it."""
    return detect_scale(text)


# ---- texts that differ only in their digits -------------------------------------------------
#
# "$12.5M" and "$48.3M" are read by the same rules to the same currency, scale and notes: no rule
# looks at which digits there are, only at how many, where the marks are, and whether the first
# is a zero. So the rules run for the first text of each form, and the next ones get its answer
# with their own digits. A zero is remembered as it was written. Two numbers, as in a range, and
# whatever was refused always go through the rules.

_ONE_NUMBER = re.compile(r"([^0-9]*)([0-9][0-9.,]*)([^0-9]*)")
#: Every digit as 1, in bytes: that is faster than in text.
_ANY_DIGIT = bytes.maketrans(b"0123456789", b"1111111111")
_LONGEST_FORM = 60
_MOST_FORMS = 4096


class _Known(NamedTuple):
    #: The place of the last written digit, as a power of ten.
    exponent: int
    #: Whether zeros at the end stay, as in "5.00".
    zeros: bool
    negative: bool
    amount: Amount


_FORMS: dict[tuple[object, ...], _Known] = {}


def _form(
    text: str, settings: tuple[object, ...]
) -> tuple[tuple[object, ...], str, re.Match[str]] | None:
    """What this text has in common with others, its digits, and its parts."""
    if type(text) is not str or len(text) > _LONGEST_FORM:
        return None
    match = _ONE_NUMBER.fullmatch(text)
    if match is None:
        return None
    before, number, after = match.groups()
    digits = number.replace(".", "").replace(",", "")
    shape: object = number.encode().translate(_ANY_DIGIT)
    if number[0] == "0":
        shape = (shape, "" if digits.strip("0") else number)
    scale = settings[0]
    # Two scales are equal whatever their text, which says if their language has decimal commas.
    written = scale.text if type(scale) is Scale else None
    return (before, shape, after, written, settings), digits, match


def _remember(key: tuple[object, ...], digits: str, match: re.Match[str], amount: Amount) -> None:
    if amount.is_range or not amount.quantum:
        return
    exponent = amount.quantum.adjusted()
    before, number, _ = match.groups()
    mark = max(number.rfind("."), number.rfind(","))
    fraction = len(number) - 1 - mark if mark >= 0 else 0
    if exponent < 0 and not fraction and before.endswith("."):
        return  # ".5": the mark is not in the number here
    known = _Known(exponent, exponent == -fraction, amount.low.is_signed(), amount)
    if _filled(known, digits, amount.text).low.as_tuple() != amount.low.as_tuple():
        return
    if len(_FORMS) >= _MOST_FORMS:
        _FORMS.clear()
    _FORMS[key] = known


def _filled(known: _Known, digits: str, text: str) -> Amount:
    exponent, zeros, negative, amount = known
    if exponent >= 0:
        value = Decimal(digits + "0" * exponent)
    elif digits.strip("0"):
        digits = digits.zfill(1 - exponent)
        written = f"{digits[:exponent]}.{digits[exponent:]}"
        value = Decimal(written if zeros else written.rstrip("0").rstrip("."))
    else:
        value = Decimal(0)
    return amount._with_value(value.copy_negate() if negative else value, text)


def _finish(amount: Amount, **fields: object) -> Amount:
    """Set fields of an amount that was just made and that nobody else has. ``replace`` would
    check its numbers again each time, which took a quarter of the time of reading a cell."""
    for name, value in fields.items():
        object.__setattr__(amount, name, value)
    return amount


def _scale_of_row(scale: Scale, label: str) -> Scale | None:
    """The scale in the row's own name, "Assets (in billions)", if the header states another."""
    part = row_scale(label)
    if part is None:
        return None
    try:
        own = detect_scale(part)
    except AmbiguousAmount:
        return None
    if own is None or own.multiplier in (1, scale.multiplier):
        return None
    money = own if currencies(own) else scale
    return replace(
        scale, multiplier=own.multiplier, currency=money.currency,
        currency_options=money.currency_options,
    )


def _for_row(scale: Scale, label: str | None, context: _Context) -> Scale:
    """The header as it applies to this row."""
    if label is None or not label.strip():
        if scale.exceptions and scale.multiplier > 1 and not only_taxes(scale.exceptions):
            context.note(
                f"the header leaves out {' and '.join(scale.exceptions)}: "
                "pass label= to check that this row is not one of them"
            )
        return scale
    own = _scale_of_row(scale, label)
    if own is not None:
        context.note(f"{label!r} states its own scale", 1.0)
        scale = own
    try:
        covered, keeps_currency = covers(scale, label)
    except AmbiguousAmount as exc:
        context.header_unclear = exc
        return scale
    if covered:
        if scale.multiplier > 1 and not names_money(label):
            context.row_note = f"{label!r} {ASSUMED_MONEY}"
        return scale
    context.note(f"{label!r} is left out of the header's scale", 1.0)
    if keeps_currency:
        return replace(scale, multiplier=1)
    return Scale(1)


# ---- tokens --------------------------------------------------------------------------------


def _tokenize(text: str, tidied: str, mark: str | None) -> list[_Token]:
    tokens = []
    plain = unit_in_english(unit_after(tidied), header=False)
    for match in _TOKEN.finditer(join_groups(plain, mark)):
        kind = str(match.lastgroup)
        if kind == "bad":
            char = match.group()
            if char.isdigit() or char.isnumeric():
                raise NotAnAmount(f"{char!r} is not a digit 0-9; other digits are not read yet")
            raise NotAnAmount(f"unexpected {char!r} in {text!r}")
        if kind != "space":
            written = match.group()
            tokens.append(_Token(kind, written, written.rstrip(".").lower()))
    return tokens


def _read(text: str, context: _Context) -> Amount:
    if len(text) > _MAX_LENGTH:
        raise NotAnAmount(f"too long for one amount ({len(text)} characters)")
    tidied = tidy(text)
    if _TWO_NUMBERS.search(tidied):
        raise AmbiguousAmount(
            f"{text!r} is a range or two numbers: write a range with a space on both sides of its "
            "dash, or on neither"
        )
    tokens = _tokenize(text, tidied, context.decimal_mark)
    if not any(t.kind == "num" for t in tokens):
        raise NotAnAmount(f"no number in {text!r}")
    if any(t.word in _ONE_SIDED for t in tokens) or tokens[-1].text == "+":
        raise NotAnAmount(f"{text!r} is a limit on an amount, not an amount")
    if any(t.word in ("dr", "debit") for t in tokens):
        raise NotAnAmount(f"{text!r} is a debit: whether that is negative depends on the account")

    tokens, basis = _take_basis(tokens)
    tokens, approximate = _take_approximate(tokens)
    if tokens and tokens[-1].text in ("/-", "/="):  # ₹500/-: "and no paise"
        if context.scale is not None and context.scale.multiplier > 1:
            raise AmbiguousAmount(
                f"{text!r} is written out in full, but its header states a scale"
            )
        tokens = tokens[:-1]
    sides = [_side(part, text) for part in _split(tokens, text)]
    amount = _range(sides[0], sides[1], text, context) if len(sides) == 2 else _single(
        sides[0], text, context
    )
    return _finish(amount, approximate=approximate, basis=basis)


def _take_basis(tokens: list[_Token]) -> tuple[list[_Token], Basis]:
    """A lone "gross" or "net" at either end, with or without brackets."""
    for basis in (Basis.GROSS, Basis.NET):
        words = [t.word for t in tokens]
        if words[-3:] == ["(", basis.value, ")"]:
            return tokens[:-3], basis
        if words[-1:] == [basis.value]:
            return tokens[:-1], basis
        if words[:1] == [basis.value]:
            return tokens[1:], basis
    return tokens, Basis.UNSPECIFIED


def _take_approximate(tokens: list[_Token]) -> tuple[list[_Token], bool]:
    words = [t.word for t in tokens]
    if words[0] in _APPROXIMATE:
        return tokens[1:], True
    if len(words) > 1 and words[1] == "~" and tokens[0].kind == "cur":
        return [tokens[0], *tokens[2:]], True
    if words[-1] in ("approx", "approximately"):
        return tokens[:-1], True
    if len(words) > 3 and words[-3] == "(" and words[-1] == ")" and words[-2] in _APPROXIMATE:
        return tokens[:-3], True
    return tokens, False


def _split(tokens: list[_Token], text: str) -> list[list[_Token]]:
    """The two ends of a range, or the one amount there is."""
    joiners = {"-", "to"}
    if tokens and tokens[0].word in ("between", "from"):
        joiners = {"and"} if tokens[0].word == "between" else {"to"}
        tokens = tokens[1:]
        needed = True
    else:
        needed = False
    cuts = []
    for i, token in enumerate(tokens):
        # A dash before any number is a minus sign.
        if token.word in joiners and any(t.kind == "num" for t in tokens[:i]):
            cuts.append(i)
    if len(cuts) > 1 or (needed and not cuts):
        raise NotAnAmount(f"{text!r} is not one amount or one range")
    if not cuts:
        return [tokens]
    return [tokens[:cuts[0]], tokens[cuts[0] + 1:]]


def _side(tokens: list[_Token], text: str) -> _Side:
    tokens = list(tokens)
    negative = _take_brackets(tokens, text)
    marks: list[_Token] = []
    signed = False
    while tokens and tokens[0].kind != "num":
        first = tokens.pop(0)
        if first.text in "+-" and not signed and not negative:
            signed = True
            negative = first.text == "-"
        elif currency_of(first.text):
            marks.append(first)
        else:
            raise NotAnAmount(f"{first.text!r} in {text!r} is not part of an amount")
    while tokens and tokens[-1].kind != "num" and currency_of(tokens[-1].text):
        marks.append(tokens.pop())
    if not tokens:
        raise NotAnAmount(f"no number on one side of {text!r}")
    if len(marks) > 1 and len({m.text for m in marks}) < len(marks):
        raise NotAnAmount(f"{text!r} repeats its currency")
    options: tuple[str, ...] = ()
    for mark in marks:
        options = _narrow(options, currency_of(mark.text), text)

    numbers: list[str] = []
    scales: list[list[_Token]] = []
    percent: int | None = None
    i = 0
    while i < len(tokens):
        if tokens[i].text == "," or tokens[i].word == "and":
            # Joins parts: "1 crore, 25 lakh". Never first, never last, never after a bare number.
            if not numbers or not scales[-1] or i + 1 == len(tokens):
                raise NotAnAmount(f"unexpected {tokens[i].text!r} in {text!r}")
            i += 1
        if tokens[i].kind != "num":
            raise NotAnAmount(f"{tokens[i].text!r} in {text!r} is not part of an amount")
        numbers.append(tokens[i].text)
        i += 1
        run: list[_Token] = []
        while i < len(tokens) and tokens[i].kind == "word" and _is_scale(tokens[i].text):
            run.append(tokens[i])
            i += 1
        scales.append(run)
        percent, used = _percent(tokens[i:])
        if used:
            i += used
            if i < len(tokens) or run or len(numbers) > 1 or options:
                raise NotAnAmount(f"{text!r} mixes a percentage with something else")
    return _Side(numbers, scales, negative, options, percent)


def _take_brackets(tokens: list[_Token], text: str) -> bool:
    """Accounting brackets, removed in place: True if there were any."""
    at = [i for i, t in enumerate(tokens) if t.text in ("(", ")")]
    if not at:
        return False
    if len(at) != 2 or tokens[at[0]].text != "(" or tokens[at[1]].text != ")":
        raise NotAnAmount(f"the brackets in {text!r} do not match")
    inside = tokens[at[0] + 1:at[1]]
    outside = tokens[:at[0]] + tokens[at[1] + 1:]
    if (
        not any(t.kind == "num" for t in inside)
        or any(t.kind == "num" or t.text in ("+", "-") for t in outside)
        or any(t.text in ("+", "-") for t in inside)
    ):
        raise NotAnAmount(f"the brackets in {text!r} are not around one amount")
    del tokens[at[1]], tokens[at[0]]
    return True


def _is_scale(text: str) -> bool:
    word = text.rstrip(".")
    return (
        word.lower() in SCALE_WORDS or word.lower() == "hundred"
        or word in SCALE_LETTERS or word in UNIT_LETTERS
    )


def _percent(tokens: list[_Token]) -> tuple[int | None, int]:
    """The unit these tokens start with, as a power of ten of one percent, and its length."""
    words = [t.word for t in tokens[:2]]
    if words[:1] and words[0] in _PERCENT:
        return _PERCENT[words[0]], 1
    if words == ["per", "cent"]:
        return 0, 2
    if words in (["basis", "points"], ["basis", "point"]):
        return -2, 2
    return None, 0


def _narrow(a: tuple[str, ...], b: tuple[str, ...], text: str) -> tuple[str, ...]:
    shared = narrow(a, b)
    if a and b and not shared:
        raise NotAnAmount(f"{text!r} has two different currencies")
    return shared


# ---- values --------------------------------------------------------------------------------


def _money(options: Iterable[str], context: _Context) -> bool:
    """Whether anything says this is money, so a lone L is lakh and not litres."""
    header = context.scale
    return bool(
        tuple(options) or context.default_currency
        or (header and currencies(header))
    )


def _dot_settled(options: tuple[str, ...], context: _Context) -> bool:
    if context.scale is not None and context.scale.multiplier > 1:
        return True
    return bool(options) and (set(options) <= {"INR", "PKR", "NPR", "LKR", "MUR", "SCR", "GBP"})


def _exponent(
    run: list[_Token], number: Number, money: bool, alone: bool, text: str, context: _Context
) -> int:
    """The power of ten of the scale words after one number."""
    words = [t.text.rstrip(".") for t in run]
    if len(words) == 2:
        both = stacked(*words)
        if both is None:
            raise NotAnAmount(f"{' '.join(words)!r} is not a scale")
        return both
    if len(words) != 1 or words[0].lower() == "hundred":
        raise NotAnAmount(f"{' '.join(words)!r} is not a scale")
    word = words[0]
    if word.lower() == "cr":
        return _cr(number, word, alone, text, context)
    if word in SCALE_LETTERS:
        return SCALE_LETTERS[word]
    if word in UNIT_LETTERS:
        places, unit = UNIT_LETTERS[word]
        if word in "tT" and _NORDIC.search(text):
            raise AmbiguousAmount(
                f"{word!r} in {text!r} is thousands in Nordic reports and trillions in English: "
                "write the full word"
            )
        if money or not alone:
            return places
        value = shift(number.value, places)
        raise AmbiguousAmount(
            f"{word!r} in {text!r} is a scale or {unit}: write a currency or the full word",
            (f"{value:f}", f"{number.value:f} {unit}"),
        )
    return SCALE_WORDS[word.lower()]


def _is_continental(run: list[_Token], context: _Context) -> bool:
    return any(t.word in CONTINENTAL for t in run) if run else context.continental


def _cr(number: Number, word: str, alone: bool, text: str, context: _Context) -> int:
    if context.cr == "credit":
        context.note("Cr was read as a credit", 1.0)
        return 0
    if context.cr is None and alone and (number.decimals == 2 or word == "CR"):
        if number.grouped and number.decimals == 2:
            raise AmbiguousAmount(
                f"Cr in {text!r} is crore, or credit as bank statements write it: "
                'pass cr="crore" or cr="credit"',
                (f"{shift(number.value, 7):f}", f"{number.value:f} credit"),
            )
        context.note(f"{word} was read as crore, not credit")
    return 7


def _value(side: _Side, money: bool, settled: bool, text: str, context: _Context
           ) -> tuple[Decimal, Decimal]:
    """The value and the size of its last written digit, before any header scale."""
    last: int | None = None
    parts: list[Decimal] = []
    quantum = Decimal(1)
    alone = len(side.numbers) == 1
    for index, (digits, run) in enumerate(zip(side.numbers, side.scales, strict=True)):
        number = read_number(
            digits, mark=context.decimal_mark,
            dot_settled=settled or bool(run) or side.percent is not None,
            continental=side.percent is None and _is_continental(run, context),
        )
        if not run and not alone:
            raise AmbiguousAmount(
                f"{digits!r} in {text!r} has no scale: the rest of the amount, or more of the "
                "scale before it?"
            )
        places = _exponent(run, number, money, alone, text, context) if run else 0
        value = shift(number.value, places)
        if last is not None and (places >= last or value >= Decimal(10) ** last):
            raise NotAnAmount(f"the parts of {text!r} do not add up to one amount")
        if number.decimals and index < len(side.numbers) - 1:
            raise NotAnAmount(f"{text!r} looks like two amounts")
        last = places
        parts.append(value)
        quantum = shift(Decimal(1), places - number.decimals)
    total = parts[0]
    for part in parts[1:]:
        total = exact_add(total, part)
    # Not -total: that rounds to the caller's decimal precision.
    return (total.copy_negate() if side.negative and total else total), quantum


def _single(side: _Side, text: str, context: _Context) -> Amount:
    if side.percent is not None:
        value, quantum = _value(side, False, False, text, context)
        value, quantum = shift(value, side.percent), shift(quantum, side.percent)
        if context.scale is not None and context.scale.multiplier > 1:
            context.note("a percentage is not scaled by the header", 1.0)
        return Amount(value, value, Kind.PERCENT, quantum=quantum)
    money = _money(side.options, context)
    value, quantum = _value(side, money, _dot_settled(side.options, context), text, context)
    if side.scales == [[]]:
        value, quantum = _under_header(value, quantum, context)
    else:
        _own_scale(side.scales, context)
    currency, options = _currency(side.options, text, context)
    return Amount(value, value, Kind.AMOUNT, currency, options, quantum=quantum)


def _under_header(value: Decimal, quantum: Decimal, context: _Context) -> tuple[Decimal, Decimal]:
    if context.header_unclear is not None:
        raise context.header_unclear
    if context.scale is None:
        return value, quantum
    if context.row_note:
        context.note(context.row_note)
    return shift(value, context.scale.places), shift(quantum, context.scale.places)


def _own_scale(scales: list[list[_Token]], context: _Context) -> None:
    if context.scale is not None and context.scale.multiplier > 1:
        written = " ".join(t.text for t in scales[-1])
        context.note(f"the cell's own scale ({written}) was used, not the header's")


def _currency(
    options: tuple[str, ...], text: str, context: _Context
) -> tuple[str | None, tuple[str, ...]]:
    header = context.scale
    if header is not None:
        stated = currencies(header)
        shared = narrow(options, stated)
        if options and stated and not shared:
            raise CurrencyMismatch(
                f"{text!r} is in {'/'.join(options[:3])}, "
                f"but its header says {'/'.join(stated[:3])}"
            )
        options = shared
    default = context.default_currency
    if default is not None and len(options) != 1:
        if not options:
            context.note(f"no currency written: {default} by default")
            options = (default,)
        elif default in options:
            options = (default,)
    if len(options) == 1:
        return options[0], ()
    if options:
        context.note(f"the currency is open: {', '.join(options)}", 0.5)
    return None, options


def _range(low: _Side, high: _Side, text: str, context: _Context) -> Amount:
    if low.negative or high.negative:
        raise NotAnAmount(f"{text!r}: ranges of negative amounts are not read")
    options = _narrow(low.options, high.options, text)

    if low.percent is not None or high.percent is not None:
        if high.percent is None or options or low.scales != [[]] or high.scales != [[]]:
            raise NotAnAmount(f"{text!r} mixes a percentage with an amount")
        if low.percent is None:
            low.percent = high.percent
        ends = [_value(s, False, False, text, context) for s in (low, high)]
        a, b = (shift(e[0], s.percent or 0) for e, s in zip(ends, (low, high), strict=True))
        _ascending(a, b, text)
        return Amount(a, b, Kind.PERCENT, quantum=shift(ends[1][1], high.percent))

    bare_low, bare_high = low.scales == [[]], high.scales == [[]]
    money = _money(options, context)
    settled = _dot_settled(options, context) or not (bare_low and bare_high)
    if bare_high and not bare_low:
        raise AmbiguousAmount(f"the second number in {text!r} has no scale")
    if bare_low and not bare_high:
        _share_scale(low, high, settled, text, context)
    a, quantum = _value(low, money, settled, text, context)
    b, last = _value(high, money, settled, text, context)
    if bare_low and bare_high:
        _not_years(low.numbers[0], high.numbers[0], options, text, context)
        a, _ = _under_header(a, quantum, context)
        b, last = _under_header(b, last, context)
    else:
        _own_scale(high.scales, context)
    _ascending(a, b, text)
    currency, options = _currency(options, text, context)
    return Amount(a, b, Kind.AMOUNT, currency, options, quantum=last)


#: How many times the first end the second may be, if both have a currency and one a scale.
_CLOSE = 10


def _share_scale(low: _Side, high: _Side, settled: bool, text: str, context: _Context) -> None:
    """``50-60k`` shares its scale; ``₹50,000 - 1 lakh`` does not.

    A currency on both sides, as in ``$5 to $10 million``, leaves a doubt: people mean 5 million,
    but a program that writes each end by itself means $5. Reports that write it so have ends
    close together, so far apart is unclear, and close is read with a note.
    """
    first, second = (
        read_number(
            s.numbers[0], mark=context.decimal_mark, dot_settled=settled,
            continental=_is_continental(high.scales[0], context),
        ).value
        for s in (low, high)
    )
    if first < second:
        if low.options and high.options and first:
            if second > _CLOSE * first:
                raise AmbiguousAmount(
                    f"the first number in {text!r} has a currency and no scale: it may be written "
                    "out in full, or share the second's scale"
                )
            context.note("the first number was taken to share the second's scale")
        low.scales = [high.scales[0]]
    elif first < 1000 or (context.scale is not None and context.scale.multiplier > 1):
        raise AmbiguousAmount(
            f"the first number in {text!r} has no scale and cannot share the second's"
        )


def _ascending(low: Decimal, high: Decimal, text: str) -> None:
    if low >= high:
        raise NotAnAmount(f"{text!r} does not run from a smaller to a larger amount")


def _not_years(
    low: str, high: str, options: tuple[str, ...], text: str, context: _Context
) -> None:
    years = all(re.fullmatch(r"(?:19|20)[0-9]{2}", n) for n in (low, high))
    if years and not options and context.scale is None:
        raise AmbiguousAmount(f"{text!r} looks like two years")


# ---- diagnose ------------------------------------------------------------------------------


@dataclass(frozen=True, slots=True)
class Diagnostic:
    """What was read, or why nothing was."""

    text: str
    #: "ok", "assumed" (read, but see ``notes``), "unclear" or "refused".
    status: str
    amount: Amount | None = None
    reason: str = ""
    #: For "unclear": what it could mean.
    readings: tuple[str, ...] = ()
    notes: tuple[str, ...] = ()

    def __str__(self) -> str:
        lines = [f"{self.text!r}: {self.status}"]
        if self.amount is not None:
            lines.append(f"  read as {self.amount}")
        if self.reason:
            lines.append(f"  {self.reason}")
        if self.readings:
            lines.append(f"  could be: {'; '.join(self.readings)}")
        lines += [f"  note: {note}" for note in self.notes]
        return "\n".join(lines)


def diagnose(
    text: str,
    *,
    scale: Scale | str | None = None,
    label: str | None = None,
    basis: Basis | str | None = None,
    default_currency: str | None = None,
    decimal_mark: str | None = None,
    cr: str | None = None,
) -> Diagnostic:
    """:func:`parse_amount`, explaining itself instead of raising on the text."""
    # A wrong setting is the caller's mistake, not the text's: check those outside the try.
    if basis is not None:
        Basis(basis)
    try:
        amount = parse_amount(
            text, scale=scale, label=label, basis=basis, default_currency=default_currency,
            decimal_mark=decimal_mark, cr=cr,
        )
    except AmbiguousAmount as exc:
        return Diagnostic(text, "unclear", reason=str(exc), readings=exc.readings)
    except AmountError as exc:
        return Diagnostic(text, "refused", reason=str(exc))
    status = "ok" if amount.confidence == 1.0 else "assumed"
    return Diagnostic(text, status, amount, notes=amount.notes)
