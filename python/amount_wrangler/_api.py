"""The functions of the library. The rules behind them are in the Rust core, ``_core``."""

from __future__ import annotations

from collections.abc import Iterable
from decimal import Decimal
from typing import Any

from . import _core
from ._core import Amount, Scale
from ._types import Agreement, Basis, Checked, Diagnostic, Found, Kind, TypeMismatch, strict_mode

__all__ = [
    "parse_amount", "detect_scale", "diagnose", "format_amount", "format_header", "choose_unit",
    "total", "agrees", "find_agreeing", "find_amounts", "check_text",
]

#: The units of ``unit=``. Each is written as it is spelled here.
UNITS = (
    "one", "K", "thousand", "L", "lakh", "M", "mn", "million", "Cr", "crore", "B", "bn", "billion",
    "T", "trillion",
)
STYLES = ("indian", "international")


def settings(
    scale: Scale | str | None = None, label: str | None = None, basis: Basis | str | None = None,
    default_currency: str | None = None, decimal_mark: str | None = None, cr: str | None = None,
) -> tuple[Any, ...] | None:
    """What a call says beside its text, as the core takes it. None is quickest."""
    if scale is label is basis is default_currency is decimal_mark is cr is None:
        return None
    return scale, label, basis, default_currency, decimal_mark, cr


def _text(text: object, function: str, hint: str = "") -> str:
    if isinstance(text, str):
        return text
    raise TypeError(f"{function} reads text, not {type(text).__name__}{hint}")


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
    if type(text) is not str:
        _text(text, "parse_amount", ": use Amount.of() for a number")
    return _core.parse(text, settings(scale, label, basis, default_currency, decimal_mark, cr))


def detect_scale(text: str) -> Scale | None:
    """The scale and currency ``text`` states, or None if it states neither.

    Raises :class:`AmbiguousAmount` if it states two that disagree, or one that may not be a
    scale at all, as in ``Balance (Cr)``.
    """
    return _core.detect_scale(_text(text, "detect_scale"))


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
    _text(text, "parse_amount", ": use Amount.of() for a number")
    given = settings(scale, label, basis, default_currency, decimal_mark, cr)
    return _diagnostic(text, _core.diagnose(text, given))


def _diagnostic(text: str, reading: _core.Reading) -> Diagnostic:
    status, amount, reason, readings, notes = reading
    return Diagnostic(text, status, amount, reason, tuple(readings), tuple(notes))


def total(amounts: Iterable[Amount], *, strict: bool | None = None) -> Amount:
    """The sum, refusing amounts that do not mean the same thing."""
    items = list(amounts)
    for item in items:
        if not isinstance(item, Amount):
            raise TypeMismatch(
                f"cannot add a plain {type(item).__name__} and an amount: "
                "wrap the number with Amount.of(...) so its currency and basis are stated"
            )
    if strict is None:
        return _core.total(items, 2)
    with strict_mode(strict):
        return _core.total(items, 2)


# ---- writing -------------------------------------------------------------------------------


def format_amount(
    amount: Amount, style: str | None = None, *, digits: int | None = None,
    unit: str | None = None, symbol: bool | str = True, unit_name: bool = True,
    rounded_mark: bool = True, step_down: bool = False,
) -> str:
    """``€52 million`` in the "international" style, ``₹5.2 Cr`` in the "indian" one.

    Without ``style``, only rupees are written the Indian way. Every digit is
    kept unless ``digits`` says how many decimals to show; if that changes the value, the
    result starts with ``~``. Halves round away from zero. An amount that would be cut to zero
    keeps two digits instead: ``₹0.004 Cr``, never ``₹0.00 Cr``.

    For a column, where every cell needs the same form:

    ``unit``: the scale to write it in, as it should be spelled: "K", "M", "B", "T", "L", "Cr",
    "mn", "bn", or a full word; "one" for the whole number. ``digits`` decimals are then always
    shown: ``US$2.50 M``.
    ``symbol``: another mark for the currency, such as "$" for US dollars, or False for none.
    ``unit_name``: False to leave the unit out, for a column whose header states it.
    ``rounded_mark``: False to leave ``~`` out.
    ``step_down``: write an amount below a tenth of ``unit`` in a smaller one.

    What is written without ``unit``, ``symbol`` and the rest always reads back. With them it may
    not: ``₹1,250.00 Cr`` could be a bank credit, and needs ``cr="crore"``.
    """
    if not isinstance(amount, Amount):
        raise TypeError(f"format_amount writes an Amount, not {type(amount).__name__}")
    _known_unit(unit)
    if amount.kind is Kind.PERCENT and unit not in (None, "one"):
        raise TypeMismatch(f"a percentage cannot be written in {unit!r}")
    if unit is None and (step_down or not unit_name):
        # The scale would differ from amount to amount, and nothing would say which it is.
        raise ValueError("step_down and unit_name=False need a unit")
    if step_down and not unit_name:
        raise ValueError("step_down changes the unit, so unit_name cannot be False")
    _known_style(style)
    if digits is not None and (type(digits) is not int or digits < 0):
        raise ValueError(f"digits must be a whole number from 0, got {digits!r}")
    if symbol == "" and isinstance(symbol, str):
        raise ValueError("'' is not a mark: use symbol=False for none")
    mark = symbol if isinstance(symbol, str) else None if symbol else ""
    return _core.write(amount, style, digits, unit, mark, unit_name, rounded_mark, step_down)


def _known_unit(unit: str | None) -> None:
    if unit is not None and unit not in UNITS:
        raise ValueError(f"unknown unit {unit!r}: use one of {', '.join(UNITS)}")


def _known_style(style: str | None) -> None:
    if style is not None and style not in STYLES:
        raise ValueError(f'style must be "indian" or "international", got {style!r}')


def choose_unit(
    values: Iterable[Amount | Decimal | float | None], style: str | None = None, *,
    by: str = "largest", names: str = "short",
) -> str:
    """One unit for a whole column, to pass to ``format_amount(..., unit=...)``.

    The largest of T, B and M that fits, or of Cr and L in the "indian" ``style``, and "one" if
    the numbers read well in full. Without ``style``, it is "indian" if every amount is in
    Indian rupees. Signs do not count, and None and NaN are skipped.

    ``by``: "largest" fits the unit to the largest value, "middle" to the middle one, for a
    column with one row that is far larger than the rest.
    ``names``: "full" for "million" and "crore" instead of "M" and "Cr".
    """
    if by not in ("largest", "middle"):
        raise ValueError(f'by must be "largest" or "middle", got {by!r}')
    if names not in ("short", "full"):
        raise ValueError(f'names must be "short" or "full", got {names!r}')
    _known_style(style)
    sizes, rupees = [], []
    for value in values:
        if value is None or value != value:
            continue
        if isinstance(value, Amount):
            if value.kind is Kind.PERCENT:
                raise TypeMismatch("a percentage has no unit such as million")
            rupees.append(value.currency == "INR")
            sizes.append(max(value.low.copy_abs(), value.high.copy_abs()))
        else:
            size = Decimal(str(value)).copy_abs()
            sizes.append(size if size.is_finite() else Decimal("1E+99"))
    if style is None:
        only_rupees = len(rupees) == len(sizes) and all(rupees)
        style = "indian" if only_rupees else "international"
    return _core.choose_unit(sizes, style, by == "middle", names == "full")


def format_header(
    unit: str = "one", currency: str | None = None, *, symbol: str | None = None
) -> str:
    """``(US$ M)``: the header of a column whose cells leave out the currency and the unit.

    ``unit`` is one that ``format_amount`` and ``choose_unit`` use, ``currency`` an ISO code, and
    ``symbol`` another mark for it, such as "$" for US dollars. :func:`detect_scale` reads the
    header back to the same scale and currency, except that "$" is open, and that it does not take
    the 20 codes that are also words or names, such as ``ALL`` and ``TOP``, for a currency.

    A letter that would not be clear by itself is written out: ``(in millions)``. With no unit
    and no currency there is nothing to say, and the header is empty.
    """
    _known_unit(unit)
    return _core.format_header(unit, currency and _core.currency_code(currency), symbol)


# ---- comparing -----------------------------------------------------------------------------


def agrees(
    written: Amount | str, source: Amount | str, *, max_error: Decimal | str | None = None
) -> Agreement:
    """Whether ``written`` is ``source``, or ``source`` rounded to the digits that were written.

    ``₹1.34 billion`` agrees with ``₹134.31 Cr``. It works one way: a written amount with more
    digits than its source does not agree. Halves round away from zero. Every digit counts as
    written, so ``₹2,000`` agrees with ``₹1,999.60`` and not with ``₹1,960``.

    ``max_error``: how far off rounding may be, as a share: with ``"0.05"``, ``₹1 billion`` does
    not agree with ``₹134.31 Cr``. Without it, rounding by more than 5% gets a note.

    Text is read by :func:`parse_amount`, and raises what that raises.
    """
    limit = _limit(max_error)
    how = _core.agree(_amount(written), _amount(source), limit)
    return Agreement(*how)


def find_agreeing(
    written: Amount | str, sources: Iterable[Amount | str], *,
    max_error: Decimal | str | None = None,
) -> list[tuple[int, Agreement]]:
    """The place in ``sources`` of each one that ``written`` agrees with, and how it does."""
    written, limit = _amount(written), _limit(max_error)
    answers = (Agreement(*_core.agree(written, _amount(source), limit)) for source in sources)
    return [(i, answer) for i, answer in enumerate(answers) if answer]


def _amount(amount: Amount | str) -> Amount:
    if isinstance(amount, Amount):
        return amount
    if isinstance(amount, str):
        return parse_amount(amount)
    raise TypeError(
        f"agrees compares amounts or their text, not {type(amount).__name__}: "
        "use Amount.of() for a number"
    )


def _limit(max_error: Decimal | str | None) -> Decimal | None:
    if max_error is None:
        return None
    if isinstance(max_error, (bool, float)):
        raise TypeError('max_error must be a Decimal or text such as "0.05"')
    limit = Decimal(max_error)
    if not limit.is_finite() or limit < 0:
        raise ValueError(f"max_error must be a number from 0, got {max_error!r}")
    return limit


# ---- texts ---------------------------------------------------------------------------------


def find_amounts(
    text: str,
    *,
    basis: Basis | str | None = None,
    default_currency: str | None = None,
    decimal_mark: str | None = None,
    cr: str | None = None,
    plain_numbers: bool = False,
    scale: Scale | str | None = None,
) -> list[Found]:
    """Every amount in ``text``, in order: its place, and what it says or why that is unclear.

    An amount is a number with a currency, a scale or a percent sign. A plain number is none,
    and neither is a date, a period or part of a code. ``plain_numbers=True`` gives plain numbers
    too, the numbers of dates among them.

    Words that change what is said stay outside the amount, and are reported with it: ``about``
    makes it approximate, ``net`` or ``gross`` right beside it sets its basis, ``over`` sets
    ``limit`` and adds a note, and ``per share`` adds one.
    Brackets around an amount do not make it negative, as they do in a table. Amounts written in
    words, such as ``five million``, are found and refused. "From $5 to $7 million" is a range, and
    "from $5 million to $7 million" gives two amounts, since it may be a change.

    ``scale``: the unit of a text that states it once, as in "(dollars in millions)", and then
    writes ``$510``. It goes to amounts with a currency and no scale of their own, with a note.
    One that is about a single share, has cents or is written out in full is left as it stands,
    with a note, and one that may be either is unclear. Plain numbers are never scaled. A currency
    in ``scale`` is the ``default_currency``, unless that is given. Without ``scale``, a text that
    says "in millions" itself gets a note on each such amount, which is read as it stands.

    The other settings are those of :func:`parse_amount`.
    """
    given = settings(scale, None, basis, default_currency, decimal_mark, cr)
    return [_found(f) for f in _core.find(_text(text, "find_amounts"), given, plain_numbers)]


def _found(found: _core.Found) -> Found:
    text, start, end, reading, limit = found
    return Found(text, start, end, _diagnostic(text, reading), limit)


def check_text(
    text: str, sources: Iterable[Amount | Found | str], *,
    scale: Scale | str | None = None, default_currency: str | None = None,
    decimal_mark: str | None = None, cr: str | None = None,
    max_error: Decimal | str | None = None,
) -> list[Checked]:
    """Every amount and percentage in ``text``, and whether one of ``sources`` has it.

    For a text that somebody, or a language model, wrote from data: a figure that no source has
    was made up, worked out, or copied wrongly. ``sources`` are amounts, their text, or what
    :func:`find_amounts` found in the text it was written from. A figure may round its source, as
    in :func:`agrees`, and ``max_error`` limits by how much.

    "Over €5 million" is unclear unless a source is exactly that, and so is a figure whose source
    has the other sign, as in "a loss of €5 million", or is gross where the figure is net. Plain
    numbers, such as "1,200 customers", are not checked.

    ``scale``, ``decimal_mark`` and ``cr`` are for ``text``, as in :func:`find_amounts`.
    ``default_currency`` is for sources given as text too, which raise if they cannot be read.
    """
    if isinstance(sources, (str, bytes)):
        raise TypeError("sources is a list of amounts: for a text, pass find_amounts(text)")
    places, known = [], []
    for i, source in enumerate(sources):
        amount = source.amount if isinstance(source, Found) else source
        if isinstance(amount, str):
            amount = parse_amount(amount, default_currency=default_currency)
        # What find_amounts could not read supports nothing.
        if amount is None and isinstance(source, Found):
            continue
        if not isinstance(amount, Amount):
            raise TypeError(
                f"a source is an amount or its text, not {type(amount).__name__}: "
                "use Amount.of() for a number"
            )
        places.append(i)
        known.append(amount)
    given = settings(scale, None, None, default_currency, decimal_mark, cr)
    found = _core.check(_text(text, "find_amounts"), known, given, _limit(max_error))
    return [
        Checked(_found(figure), status, tuple(places[i] for i in having), tuple(notes))
        for figure, status, having, notes in found
    ]
