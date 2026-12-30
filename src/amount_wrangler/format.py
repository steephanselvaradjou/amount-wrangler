"""An amount back to text that reads as the same amount."""

from __future__ import annotations

from collections.abc import Iterable
from decimal import ROUND_HALF_UP, Context, Decimal
from typing import TYPE_CHECKING

from .vocab import DOLLARS, KRONER, RUPEES, YEN, currency_code, currency_of

if TYPE_CHECKING:
    from .types import Amount

__all__ = ["choose_unit", "format_amount", "format_header"]

#: How each currency is written. ``$`` alone would not read back as USD.
_MARKS = {"INR": "₹", "USD": "US$", "EUR": "€", "GBP": "£"}
_OPEN_MARKS = {DOLLARS: "$", RUPEES: "Rs ", YEN: "¥", KRONER: "kr "}
_STEPS = {
    "indian": ((12, " lakh Cr"), (7, " Cr"), (5, " lakh")),
    "international": ((12, " trillion"), (9, " billion"), (6, " million")),
}
#: The units of ``unit=``. Each is written as it is spelled here.
_UNITS = {
    "one": 0, "K": 3, "thousand": 3, "L": 5, "lakh": 5, "M": 6, "mn": 6, "million": 6,
    "Cr": 7, "crore": 7, "B": 9, "bn": 9, "billion": 9, "T": 12, "trillion": 12,
}
#: From large to small, as ``choose_unit`` picks them and ``step_down`` goes down them.
_LADDERS = {
    ("indian", "short"): ("Cr", "L"), ("indian", "full"): ("crore", "lakh"),
    ("international", "short"): ("T", "B", "M"),
    ("international", "full"): ("trillion", "billion", "million"),
}
_LADDER_OF = {
    **{unit: ladder for ladder in _LADDERS.values() for unit in ladder},
    "bn": ("bn", "mn"), "mn": ("mn",),
}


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
    from .types import Basis, Kind, TypeMismatch, shift

    percent = amount.kind is Kind.PERCENT
    if unit is not None and unit not in _UNITS:
        raise ValueError(f"unknown unit {unit!r}: use one of {', '.join(_UNITS)}")
    if percent and unit not in (None, "one"):
        raise TypeMismatch(f"a percentage cannot be written in {unit!r}")
    if unit is None and (step_down or not unit_name):
        # The scale would differ from amount to amount, and nothing would say which it is.
        raise ValueError("step_down and unit_name=False need a unit")
    if step_down and not unit_name:
        raise ValueError("step_down changes the unit, so unit_name cannot be False")
    if style is None:
        style = _style_of(unit, amount)
    if style not in _STEPS:
        raise ValueError(f'style must be "indian" or "international", got {style!r}')
    if digits is not None and (type(digits) is not int or digits < 0):
        raise ValueError(f"digits must be a whole number from 0, got {digits!r}")

    mark = _mark(amount, symbol)
    rounded = amount.approximate
    shown = []
    ends = [amount.low, amount.high] if amount.is_range else [amount.low]
    # Both ends of a range in the smaller one's scale: "₹1 to ₹1 lakh" could mean 1 lakh twice.
    smallest = min(end.copy_abs() for end in ends)
    places, name = 0, "%" if percent else ""
    if unit is not None and not percent:
        if step_down and smallest:
            unit = _smaller(unit, smallest)
        places, name = _UNITS[unit], "" if unit == "one" or not unit_name else f" {unit}"
    elif not percent:
        steps = _STEPS[style]
        places, name = next((s for s in steps if smallest >= Decimal(10) ** s[0]), (0, ""))
    for value in ends:
        size, word = shift(value.copy_abs(), -places), name
        text = f"{size:f}"
        if digits is not None:
            precision = max(size.adjusted(), 0) + digits + 2
            cut = size.quantize(Decimal(1).scaleb(-digits), ROUND_HALF_UP, Context(prec=precision))
            if size and not cut:
                cut = shift(Context(prec=2, rounding=ROUND_HALF_UP).plus(size), 0)
                cut = cut.normalize(Context(prec=2))
            rounded = rounded or cut != size
            size = shift(cut, 0) if cut else Decimal(0)
            text = f"{size:f}" if unit is None else f"{cut:f}"
        number = _group(text, style)
        decimals = len(number.partition(".")[2])
        if unit is None:
            if word == " Cr" and "," in number and decimals == 2:
                word = " crore"  # 12,345.25 Cr could be a bank credit
            if not word and decimals == 3:
                number += "0"  # 1.234 could be 1234 to a European reader
        sign = "-" if value < 0 and size else ""
        shown.append(f"{sign}{mark}{number}{word}")
    basis = "" if amount.basis is Basis.UNSPECIFIED else f" {amount.basis.value}"
    return ("~" if rounded and rounded_mark else "") + " to ".join(shown) + basis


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
    from .types import Amount, Kind, TypeMismatch

    if by not in ("largest", "middle"):
        raise ValueError(f'by must be "largest" or "middle", got {by!r}')
    if names not in ("short", "full"):
        raise ValueError(f'names must be "short" or "full", got {names!r}')
    if style not in (None, *_STEPS):
        raise ValueError(f'style must be "indian" or "international", got {style!r}')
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
            sizes.append(Decimal(str(value)).copy_abs())
    if not sizes:
        return "one"
    if style is None:
        only_rupees = len(rupees) == len(sizes) and all(rupees)
        style = "indian" if only_rupees else "international"
    sizes.sort()
    # Of two middle values the smaller: its unit shows both.
    size = sizes[-1] if by == "largest" else sizes[(len(sizes) - 1) // 2]
    ladder = _LADDERS[style, names]
    return next((unit for unit in ladder if size >= Decimal(10) ** _UNITS[unit]), "one")


#: What a header says when a letter alone would not be clear.
_IN_FULL = {
    "K": "thousands", "L": "lakhs", "M": "millions", "Cr": "crores", "B": "billions",
    "T": "trillions",
}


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
    if unit not in _UNITS:
        raise ValueError(f"unknown unit {unit!r}: use one of {', '.join(_UNITS)}")
    if currency is None:
        if symbol is not None:
            raise ValueError("a symbol needs its currency")
        return "" if unit == "one" else f"(in {_IN_FULL.get(unit, unit)})"
    code = currency_code(currency)
    mark = _MARKS.get(code, code)
    if symbol is not None:
        if code not in currency_of(symbol.strip()):
            raise ValueError(f"{symbol!r} is not a mark for {code}")
        mark = symbol.strip()
    if unit == "one":
        return f"({mark})"
    if unit == "T" and code in KRONER:  # thousands in Nordic reports
        unit = "trillion"
    return f"({mark} {unit})"


def _style_of(unit: str | None, amount: Amount) -> str:
    if unit in ("L", "lakh", "Cr", "crore"):
        return "indian"
    if unit is not None and _UNITS[unit] >= 6:
        return "international"
    return "indian" if amount.currency == "INR" else "international"


def _smaller(unit: str, size: Decimal) -> str:
    """``unit``, or the first below it that ``size`` is at least a tenth of."""
    ladder = _LADDER_OF.get(unit, (unit,))
    for step in ladder[ladder.index(unit):]:
        if size * 10 >= Decimal(10) ** _UNITS[step]:
            return step
    return "one"


def _mark(amount: Amount, symbol: bool | str) -> str:
    if symbol is False:
        return ""
    own = (amount.currency,) if amount.currency else amount.currency_options
    if symbol is not True:
        if not own or not set(own) <= set(currency_of(symbol.strip())):
            raise ValueError(f"{symbol!r} is not a mark for {', '.join(own) or 'no currency'}")
        return symbol
    if amount.currency:
        return _MARKS.get(amount.currency, f"{amount.currency} ")
    return _OPEN_MARKS.get(amount.currency_options, "")


def _group(number: str, style: str) -> str:
    whole, dot, fraction = number.partition(".")
    if style == "international":
        return f"{int(whole):,}{dot}{fraction}"
    head, tail = whole[:-3], whole[-3:]
    pairs: list[str] = []
    while head:
        pairs.insert(0, head[-2:])
        head = head[:-2]
    return ",".join([*pairs, tail]) + dot + fraction
