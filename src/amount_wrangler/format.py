"""An amount back to text that reads as the same amount."""

from __future__ import annotations

from decimal import ROUND_HALF_EVEN, Context, Decimal
from typing import TYPE_CHECKING

from .vocab import DOLLARS, KRONER, RUPEES, YEN

if TYPE_CHECKING:
    from .types import Amount

__all__ = ["format_amount"]

#: How each currency is written. ``$`` alone would not read back as USD.
_MARKS = {"INR": "₹", "USD": "US$", "EUR": "€", "GBP": "£"}
_OPEN_MARKS = {DOLLARS: "$", RUPEES: "Rs ", YEN: "¥", KRONER: "kr "}
_STEPS = {
    "indian": ((12, " lakh Cr"), (7, " Cr"), (5, " lakh")),
    "international": ((12, " trillion"), (9, " billion"), (6, " million")),
}


def format_amount(amount: Amount, style: str | None = None, *, digits: int | None = None) -> str:
    """``€52 million`` in the "international" style, ``₹5.2 Cr`` in the "indian" one.

    Without ``style``, only rupees are written the Indian way. Every digit is
    kept unless ``digits`` says how many decimals to show; if that changes the value, the
    result starts with ``~``.
    """
    from .types import Basis, Kind, shift

    if style is None:
        style = "indian" if amount.currency == "INR" else "international"
    if style not in _STEPS:
        raise ValueError(f'style must be "indian" or "international", got {style!r}')
    if digits is not None and (type(digits) is not int or digits < 0):
        raise ValueError(f"digits must be a whole number from 0, got {digits!r}")

    rounded = amount.approximate
    shown = []
    ends = [amount.low, amount.high] if amount.is_range else [amount.low]
    # Both ends of a range in the smaller one's scale: "₹1 to ₹1 lakh" could mean 1 lakh twice.
    smallest = min(end.copy_abs() for end in ends)
    places, unit = 0, "%" if amount.kind is Kind.PERCENT else ""
    if not unit:
        steps = _STEPS[style]
        places, unit = next((s for s in steps if smallest >= Decimal(10) ** s[0]), (0, ""))
    for value in ends:
        size, name = shift(value.copy_abs(), -places), unit
        if digits is not None:
            precision = max(size.adjusted(), 0) + digits + 2
            cut = size.quantize(
                Decimal(1).scaleb(-digits), ROUND_HALF_EVEN, Context(prec=precision)
            )
            rounded = rounded or cut != size
            size = shift(cut, 0) if cut else Decimal(0)
        number = _group(f"{size:f}", style)
        decimals = len(number.partition(".")[2])
        if name == " Cr" and "," in number and decimals == 2:
            name = " crore"  # 12,345.25 Cr could be a bank credit
        if not name and decimals == 3:
            number += "0"  # 1.234 could be 1234 to a European reader
        mark = _mark(amount)
        sign = "-" if value < 0 and size else ""
        shown.append(f"{sign}{mark}{number}{name}")
    basis = "" if amount.basis is Basis.UNSPECIFIED else f" {amount.basis.value}"
    return ("~" if rounded else "") + " to ".join(shown) + basis


def _mark(amount: Amount) -> str:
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
