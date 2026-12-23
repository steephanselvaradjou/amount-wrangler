"""Digits and separators to an exact Decimal, or a reason why not."""

from __future__ import annotations

import re
from dataclasses import dataclass
from decimal import Decimal

from .types import AmbiguousAmount, NotAnAmount

_WESTERN = re.compile(r"[1-9][0-9]{0,2}(?:,[0-9]{3})+")
_INDIAN = re.compile(r"[1-9][0-9]?(?:,[0-9]{2})*,[0-9]{3}")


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


def read_number(text: str, *, mark: str | None, dot_settled: bool) -> Number:
    """Read ``text``, which holds only digits, dots and commas.

    ``mark`` is the decimal mark if the caller stated one. ``dot_settled`` says something else
    in the text already makes a dot a decimal point.
    """
    if mark == ",":
        # Swapped, a European number is an English one.
        return _read(text.translate(str.maketrans(".,", ",.")), text, stated=True)
    dots, commas = text.count("."), text.count(",")
    if mark is None:
        # 1.234,56 and 1.234.567 can only be European.
        european = dots and commas and text.rfind(",") > text.rfind(".")
        if (european and commas == 1) or (dots > 1 and not commas):
            swapped = text.translate(str.maketrans(".,", ",."))
            whole = swapped.partition(".")[0]
            if _WESTERN.fullmatch(whole):
                return _read(swapped, text, stated=True)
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
    return _read(text, text, stated=mark is not None)


def _read(text: str, original: str, *, stated: bool) -> Number:
    whole, dot, fraction = text.partition(".")
    if "." in fraction or "," in fraction or (dot and not fraction):
        raise NotAnAmount(f"{original!r} is not a number: check its dots and commas")
    if "," in whole:
        if not _grouped(whole):
            raise NotAnAmount(
                f"{original!r} has digits grouped neither the Indian way (1,00,000) "
                "nor the international way (100,000)"
            )
        return _make(whole.replace(",", ""), fraction, True)
    return _make(whole, fraction, False)
