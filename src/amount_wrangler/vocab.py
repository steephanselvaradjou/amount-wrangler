"""The words: scales, currencies, and what each is called."""

from __future__ import annotations

import re

#: Scale words that mean one thing whatever their case, as powers of ten.
SCALE_WORDS: dict[str, int] = {
    "thousand": 3, "thousands": 3, "k": 3,
    "lakh": 5, "lakhs": 5, "lac": 5, "lacs": 5,
    "million": 6, "millions": 6, "mn": 6, "mln": 6, "mio": 6,
    "crore": 7, "crores": 7, "cr": 7, "crs": 7,
    "billion": 9, "billions": 9, "bn": 9,
    "trillion": 12, "trillions": 12, "tn": 12, "trn": 12,
}
#: Letters whose case matters, all of them clear.
SCALE_LETTERS: dict[str, int] = {"M": 6, "MM": 6, "B": 9}
#: Letters that are physical units too: scales only when something says it is money.
UNIT_LETTERS: dict[str, tuple[int, str]] = {
    "L": (5, "litres"), "l": (5, "litres"), "m": (6, "metres"), "mm": (6, "millimetres"),
    "b": (9, "bits or bytes"), "T": (12, "tonnes"), "t": (12, "tonnes"),
}
#: A first word that multiplies a second one: "lakh crore", "thousand crore".
STACKED: dict[str, int] = {"hundred": 2, "hundreds": 2, "thousand": 3, "lakh": 5, "lac": 5}
_UNDER_HUNDRED = {3, 5, 6, 7, 9}


def stacked(first: str, second: str) -> int | None:
    """The power of ten of two scale words together, or None if nobody writes that."""
    outer = STACKED.get(first.lower())
    if first in ("L", "l"):
        outer = 5
    inner = SCALE_WORDS.get(second.lower())
    if outer is None or inner is None:
        return None
    if outer == 2:
        return outer + inner if inner in _UNDER_HUNDRED else None
    return outer + inner if inner == 7 else None


def exponent_of(name: str) -> int | None:
    """The power of ten a scale name stands for, as given to ``Amount.to``."""
    words = name.split()
    if len(words) == 2:
        return stacked(*words)
    if len(words) != 1:
        return None
    word = words[0]
    if word.lower() in ("one", "unit", "units"):
        return 0
    if word in SCALE_LETTERS:
        return SCALE_LETTERS[word]
    if word in UNIT_LETTERS:
        return UNIT_LETTERS[word][0]
    return SCALE_WORDS.get(word.lower())


# ---- currencies ----------------------------------------------------------------------------

DOLLARS = ("USD", "AUD", "CAD", "SGD", "HKD", "NZD", "TWD", "MXN")
RUPEES = ("INR", "PKR", "NPR", "LKR", "MUR", "SCR")
YEN = ("JPY", "CNY")

SYMBOLS: dict[str, tuple[str, ...]] = {
    "₹": ("INR",), "€": ("EUR",), "£": ("GBP",), "$": DOLLARS, "¥": YEN, "₨": RUPEES,
    "US$": ("USD",), "A$": ("AUD",), "AU$": ("AUD",), "C$": ("CAD",), "CA$": ("CAD",),
    "S$": ("SGD",), "SG$": ("SGD",), "HK$": ("HKD",), "NZ$": ("NZD",),
}
CODES = frozenset({
    "INR", "USD", "EUR", "GBP", "AUD", "CAD", "SGD", "HKD", "NZD", "JPY", "CNY", "CHF",
    "AED", "SAR", "QAR", "KWD", "BHD", "OMR", "PKR", "NPR", "LKR", "BDT", "MUR", "SCR",
    "MYR", "THB", "IDR", "PHP", "VND", "KRW", "TWD", "ZAR", "NGN", "KES", "EGP", "BRL",
    "MXN", "SEK", "NOK", "DKK", "PLN", "CZK", "HUF", "ILS", "RUB",
})
CURRENCY_WORDS: dict[str, tuple[str, ...]] = {
    "rs": RUPEES, "rupee": RUPEES, "rupees": RUPEES, "dollar": DOLLARS, "dollars": DOLLARS,
    "euro": ("EUR",), "euros": ("EUR",),
}


def currency_of(token: str) -> tuple[str, ...]:
    """The currencies a symbol, code or word can stand for; empty if it is none."""
    if token in SYMBOLS:
        return SYMBOLS[token]
    word = token.rstrip(".")
    if word.upper() in CODES:
        return (word.upper(),)
    return CURRENCY_WORDS.get(word.lower(), ())


#: "U.S. dollars", "Indian rupees": a country settles which one is meant.
_NAMED = {
    r"(?:US|American) dollars?": "USD", r"Canadian dollars?": "CAD",
    r"Australian dollars?": "AUD", r"Singapore dollars?": "SGD",
    r"Hong Kong dollars?": "HKD", r"New Zealand dollars?": "NZD",
    r"Indian rupees?": "INR", r"Pakistani? rupees?": "PKR",
    r"Nepal(?:ese|i) rupees?": "NPR", r"Sri Lankan? rupees?": "LKR",
    r"pounds? sterling": "GBP",
}
_NAMED_PATTERNS = [
    (re.compile(r"\b" + name.replace(" ", r"\s+") + r"\b", re.IGNORECASE), code)
    for name, code in _NAMED.items()
]
_NAMED_HINT = re.compile(r"dollar|rupee|sterling", re.IGNORECASE)

#: One spelling for characters that differ only in how they were typed.
_SAME = str.maketrans({
    **dict.fromkeys("–—−‐‑", "-"), **dict.fromkeys("’‘ʼ`", "'"),
    **dict.fromkeys("\u200b\u200e\u200f\ufeff\u2060", None),
    "≈": "~", "∼": "~", "＄": "$", "％": "%", "（": "(", "）": ")",
})


def tidy(text: str) -> str:
    """``text`` with dashes, quotes, invisible characters and currency names made uniform."""
    text = re.sub(r"\bU\.\s?S\.(?:\s?A\.)?", "US", text.translate(_SAME))
    text = re.sub(r"\b(US|HK|NZ) \$", r"\1$", text)
    if _NAMED_HINT.search(text):
        for pattern, code in _NAMED_PATTERNS:
            text = pattern.sub(code, text)
    return text.strip()
