"""Digits and separators to an exact Decimal, or a reason why not."""

from __future__ import annotations

import re
from dataclasses import dataclass
from decimal import Decimal

from .types import AmbiguousAmount, NotAnAmount
from .vocab import MARKS, currency_of

_WESTERN = re.compile(r"[1-9][0-9]{0,2}(?:,[0-9]{3})+")
_INDIAN = re.compile(r"[1-9][0-9]?(?:,[0-9]{2})*,[0-9]{3}")
#: 1 234 567,89 and 1'234.50: groups set apart by one kind of space or an apostrophe.
_SPACED = re.compile(
    r"(?<![0-9.,'])(?P<whole>[1-9][0-9]{0,2}(?P<gap>['\u00a0\u202f\u2009 ])[0-9]{3}"
    r"(?:(?P=gap)[0-9]{3})*)(?:(?P<mark>[.,])(?P<rest>[0-9]+))?(?![0-9]|[.,' ][0-9])"
)
_MARK_BEFORE = re.compile(rf"(?:{MARKS}|[A-Za-z]+\.?)\s?$")


def join_groups(text: str, mark: str | None) -> str:
    """``text`` with the gaps inside its numbers closed, so that one number is one token.

    A plain space may also stand between two numbers, a note's and the amount's. It joins them
    when a currency is in front, when a decimal comma follows, or when the caller gave ``mark``.
    """
    def join(found: re.Match[str]) -> str:
        written, digits = found["mark"], re.sub(r"[^0-9]", "", found["whole"])
        if mark is not None and written not in (None, mark):
            return found.group()
        if found["gap"] == " " and written != "," and mark is None:
            before = _MARK_BEFORE.search(text[: found.start()])
            if before is None or not currency_of(before.group().strip()):
                raise AmbiguousAmount(
                    f"{found.group()!r} is one number with a space in it, or two numbers: pass "
                    'decimal_mark="." or "," if it is one',
                    (digits + (f".{found['rest']}" if written else ""),),
                )
        # Four digits or more come before the mark, so a dot here is always a decimal point.
        return digits + (("," if mark == "," else ".") + found["rest"] if written else "")

    return _SPACED.sub(join, text)


@dataclass(frozen=True, slots=True)
class Number:
    value: Decimal
    grouped: bool
    #: Digits written after the decimal mark.
    decimals: int


def _make(whole: str, fraction: str, grouped: bool) -> Number:
    text = f"{whole or '0'}.{fraction}" if fraction else whole
    return Number(Decimal(text), grouped, len(fraction))


def _grouped(text: str) -> bool:
    return bool(_WESTERN.fullmatch(text) or _INDIAN.fullmatch(text))


def read_number(
    text: str, *, mark: str | None, dot_settled: bool, continental: bool = False
) -> Number:
    """Read ``text``, which holds only digits, dots and commas.

    ``mark`` is the decimal mark if the caller stated one. ``dot_settled`` says something else
    in the text already makes a dot a decimal point. ``continental``: the scale is written in a
    language that has a decimal comma, as in "Mio.", so one dot or comma is less clear.
    """
    if mark == ",":
        # Swapped, a European number is an English one.
        return _read(text.translate(str.maketrans(".,", ",.")), text)
    dots, commas = text.count("."), text.count(",")
    if mark is None:
        # 1.234,56 and 1.234.567 can only be European.
        european = dots and commas and text.rfind(",") > text.rfind(".")
        if (european and commas == 1) or (dots > 1 and not commas):
            swapped = text.translate(str.maketrans(".,", ",."))
            whole = swapped.partition(".")[0]
            if _WESTERN.fullmatch(whole):
                return _read(swapped, text)
        if continental and dots + commas == 1:
            whole, _, fraction = re.split(r"([.,])", text)
            if len(fraction) == 3 and 1 <= len(whole) <= 3 and whole[0] != "0":
                raise AmbiguousAmount(
                    f"{text!r} is {whole}{fraction} or {whole}.{fraction}: its scale is written in "
                    'a language that has a decimal comma, so pass decimal_mark="." or ","',
                    (whole + fraction, f"{whole}.{fraction}"),
                )
            if commas and whole and fraction:
                return _read(f"{whole}.{fraction}", text)
        if dots == 1 and not commas and not dot_settled:
            whole, _, fraction = text.partition(".")
            if len(fraction) == 3 and 1 <= len(whole) <= 3 and whole[0] != "0":
                raise AmbiguousAmount(
                    f"{text!r} is a decimal in English and {whole}{fraction} where a dot "
                    'groups thousands: pass decimal_mark="." or ","',
                    (text, whole + fraction),
                )
        if commas == 1 and not dots:
            whole, _, fraction = text.partition(",")
            if whole and 1 <= len(fraction) <= 2:
                raise AmbiguousAmount(
                    f"{text!r} is a decimal comma or a mistyped group of digits: pass "
                    'decimal_mark="," if it is a decimal',
                    (f"{whole}.{fraction}",),
                )
    return _read(text, text)


def _read(text: str, original: str) -> Number:
    whole, dot, fraction = text.partition(".")
    if "." in fraction or "," in fraction or (dot and not fraction):
        raise NotAnAmount(f"{original!r} is not a number: check its dots and commas")
    if "," in whole:
        if not _grouped(whole):
            raise NotAnAmount(
                f"{original!r} has commas in the wrong places for 1,234,567 or 12,34,567"
            )
        return _make(whole.replace(",", ""), fraction, True)
    return _make(whole, fraction, False)
