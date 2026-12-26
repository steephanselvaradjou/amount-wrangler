"""What a table header or note says about scale: ``(US$ in millions)``, ``£'000``, ``₹ crore``."""

from __future__ import annotations

import re

from .types import AmbiguousAmount, Scale
from .vocab import (
    CODES,
    SCALE_LETTERS,
    SCALE_WORDS,
    STACKED,
    UNIT_LETTERS,
    currency_of,
    stacked,
    tidy,
)

__all__ = ["detect_scale", "covers"]

_TOKEN = re.compile(
    r"(?P<thousands>(?<![0-9.,])'?\s?000(?:'?s)?(?![0-9.,]))"
    r"|(?P<cur>(?<![A-Za-z])(?:US|HK|NZ|CA|AU|SG|A|C|S)\$|[₹$€£¥₨])"
    r"|(?P<num>[0-9][0-9.,]*)"
    r"|(?P<word>[A-Za-z]+\.?)"
    r"|(?P<other>\S)"
)
_EXCEPT = re.compile(r"\b(?:except(?:ing)?(?:\s+for)?|excluding|other\s+than)\b", re.IGNORECASE)
_UNLESS = re.compile(
    r"\b(?:unless|except\s+(?:where|when|as|if|otherwise))\b"
    r"(?:(?!\bexcept|\bexcluding)[^),;|])*",
    re.IGNORECASE,
)
#: A clause that goes back to stating the scale: "in ₹ crore", "₹ in lakhs", "figures in millions".
_RESUMES = re.compile(
    r"(?!.*\b(?:per|shares?|EPS)\b)\s*(?:(?:all\s+)?(?:amounts?|figures?)\s+(?:are\s+)?)?"
    r"(?:in\b|[₹$€£]|(?:Rs|INR|USD|EUR|GBP|rupees|dollars)\b)",
    re.IGNORECASE,
)
#: "Cr" is not here: alone it may be credit. These are scales wherever they stand.
_CR = ("Cr", "cr", "CR")
_STRONG = {w for w in SCALE_WORDS if w not in ("cr", "k")}
#: After "₹ in", these say the numbers are written out in full.
_IN_FULL = {"full", "units", "unit", "actuals", "actual", "absolute", "whole", "figures"}
_COUNTS = {
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "tens",
    "eleven", "twelve", "fifteen", "twenty", "thirty", "forty", "fifty", "sixty", "seventy",
    "eighty", "ninety", "hundred", "hundreds", "million", "millions", "crore", "crores", "lakh",
    "lakhs", "thousand", "thousands",
}
#: Row markers and the sums made of them, "(f)" and "[(a)/(b)]": "(b)" is not billions.
_MARKERS = re.compile(r"^\s*\(?[a-z]\)\s+(?=\w)|\([a-z]\)(?:\s*[-+/*x]\s*\([a-z]\))+")


def detect_scale(text: str) -> Scale | None:
    """The scale and currency ``text`` states, or None if it states neither.

    Raises :class:`AmbiguousAmount` if it states two that disagree, or one that may not be a
    scale at all, as in ``Balance (Cr)``.
    """
    if not isinstance(text, str):
        raise TypeError(f"detect_scale reads text, not {type(text).__name__}")
    main = _UNLESS.sub(" ", _MARKERS.sub(" ", tidy(text)))
    exceptions: tuple[str, ...] = ()
    cut = _EXCEPT.search(main)
    if cut:
        rest = re.split(r"[);:|]", main[cut.end():], maxsplit=1)
        # "All amounts, except per share data, in ₹ crore": the scale comes after.
        first, *others = rest[0].split(",")
        scales = [part for part in others if _RESUMES.match(part)]
        left_out = ",".join([first, *(part for part in others if part not in scales)])
        exceptions = (left_out.strip(" ,.:"),) if left_out.strip(" ,.:") else ()
        main = " ".join([main[: cut.start()], *scales, *(f") {part}" for part in rest[1:])])

    tokens = _split_glued([(str(m.lastgroup), m.group()) for m in _TOKEN.finditer(main)])
    places: dict[int, str] = {}
    options: tuple[str, ...] = ()
    doubtful: str | None = None
    i = 0
    #: Set where a unit is stated but not understood. Taking it as "no scale" would be a
    #: silent error of the size of the scale.
    unread: str | None = None
    while i < len(tokens):
        kind, word = tokens[i][0], tokens[i][1].rstrip(".")
        previous = tokens[i - 1] if i else ("", "")
        found = currency_of(tokens[i][1]) if kind in ("cur", "word") else ()
        if found:
            shared = tuple(c for c in options if c in found) if options else found
            if not shared:
                raise AmbiguousAmount(f"{text!r} names two currencies: which one applies here?")
            options = shared
            i += 1
            continue
        if kind == "word":
            step, power, weak = _scale_at(tokens, i)
            after = i + max(step, 1)
            following = tokens[after][1] if after < len(tokens) else ""
            before = previous[1].lower().rstrip(".")
            if not step:
                if before == "in" and i > 1 and _is_currency(tokens[i - 2]):
                    if word.lower() not in _IN_FULL:
                        unread = word
                elif (
                    _is_currency(previous) and following == ")" and tokens[i - 2][1] == "("
                    and word.lower() not in _IN_FULL | {"only", "net", "gross", "each"}
                ):
                    unread = word  # (₹ Lkhs)
            elif previous[0] == "num":
                # "above ₹10 lakh" is an amount; "₹ in 100 crore" is a scale nobody else uses.
                if i > 1 and tokens[i - 2][1].lower() == "in":
                    unread = f"{previous[1]} {word}"
            elif before == "per" or (before == "-" and i > 1 and tokens[i - 2][0] == "num"):
                pass  # a rate, or "10-K"
            elif before == "/":
                # "₹/million" is a rate, "Rs/Lakhs" a scale, "assets/ million" one that has lost
                # its currency sign. "Dr/Cr" is neither.
                if not weak or (i > 1 and _is_currency(tokens[i - 2])):
                    unread = f"/{word}"
            elif before in _COUNTS:
                unread = f"{before} {word}"
            elif any(t[1].lower() == "nearest" for t in tokens[max(i - 2, 0):i]):
                # The figures may be cut to thousands, or written out and only rounded to them.
                doubtful = word
            elif not weak or _is_currency(previous):
                places[power] = word
            elif _is_currency(("", following)) and word not in ("T", "t", "L", "l"):
                places[power] = word  # k€, M USD
            elif _is_currency(("", following)):
                unread = word  # T€ is thousands in German, not trillions
            elif (options and (before in ("in", "") or (before == "(" and word[:2] in _CR))) or (
                before == "in" and word not in UNIT_LETTERS
            ):
                places[power] = word
            elif before == "in" or (
                before == "(" and following == ")" and word != "B"
            ) or len(tokens) == step:
                doubtful = word
            i += max(step, 1)
            continue
        if kind == "thousands" and (
            word.strip() != "000" or previous[0] == "cur" or currency_of(previous[1])
            or previous[1].lower() == "in"
        ):
            places[3] = "'000"
        i += 1

    if unread:
        raise AmbiguousAmount(f"{text!r} states a unit that is not understood: {unread!r}")
    if len(places) > 1:
        raise AmbiguousAmount(
            f"{text!r} states more than one scale ({', '.join(places.values())})"
        )
    if doubtful and not places:
        raise AmbiguousAmount(
            f"{doubtful!r} in {text!r} may not be the scale of the figures: "
            "if it is, pass it as a full word, such as \"crore\""
        )
    if not places and not options:
        return None
    return Scale(
        10 ** next(iter(places), 0),
        options[0] if len(options) == 1 else None,
        options if len(options) > 1 else (),
        exceptions, text,
    )


def _is_currency(token: tuple[str, str]) -> bool:
    return bool(currency_of(token[1]))


def _split_glued(tokens: list[tuple[str, str]]) -> list[tuple[str, str]]:
    """``USDm`` is a code and a scale."""
    out = []
    for kind, word in tokens:
        bare = word.rstrip(".")
        if (
            kind == "word" and len(bare) > 3 and bare[:3] in CODES and not currency_of(word)
            and (bare[3:].lower() in SCALE_WORDS or bare[3:] in {*SCALE_LETTERS, *UNIT_LETTERS})
        ):
            out += [("word", bare[:3]), ("word", bare[3:])]
        elif (
            kind == "word" and len(bare) in (4, 5) and bare[-3:] in CODES
            and bare[:-3] in {"k", "K", "m", "M", "T", "t", "bn", "Mn", "mn"}
        ):
            out += [("word", bare[:-3]), ("word", bare[-3:])]  # mUSD, TEUR
        else:
            out.append((kind, word))
    return out


def _scale_at(tokens: list[tuple[str, str]], i: int) -> tuple[int, int, bool]:
    """Tokens used, power of ten, and whether it needs a currency beside it to count."""
    word = tokens[i][1].rstrip(".")
    after = [t[1].rstrip(".") for t in tokens[i + 1:i + 3]]
    if word.lower() in STACKED or word in ("L", "l"):
        joined = after[1:2] if after[:1] == ["of"] else after[:1]
        both = stacked(word, joined[0]) if joined else None
        if both is not None:
            return (3 if after[0] == "of" else 2), both, False
    if word.lower() in _STRONG:
        return 1, SCALE_WORDS[word.lower()], False
    if word.lower() == "hundreds":
        return 1, 2, False
    if word.lower() == "hundred":
        return 1, 2, True
    if word.lower() in ("cr", "k"):
        return 1, SCALE_WORDS[word.lower()], True
    if word in SCALE_LETTERS:
        return 1, SCALE_LETTERS[word], True
    if word in UNIT_LETTERS:
        return 1, UNIT_LETTERS[word][0], True
    return 0, 0, False


# ---- exceptions ----------------------------------------------------------------------------

_PER_SHARE = re.compile(
    r"/\s?share\b|\bper[\s-]+(?:[\w.]+[\s-]+){0,3}?(?:shares?|units?|ads|adrs?)\b|\b(?:EPS|DPS|EPU)\b",
    re.IGNORECASE,
)
#: The rows under an "Earnings per share" heading: the heading is what says so, not the label.
_UNDER_HEADING = re.compile(r"\W*(?:basic|diluted)(?:\W+(?:and|&)?\W*diluted)?\W*", re.IGNORECASE)
_SHARES = re.compile(r"(?<!per )(?<!per-)\b(?:shares?|share counts?)\b", re.IGNORECASE)
_SHARE_COUNT = re.compile(
    r"\bshares?\b.*\b(?:outstanding|count)\b|\b(?:number|no\.?|nos\.?)\s+of\b"
    r"|\bweighted\b.*\bshares?\b|^\W*(?:basic|diluted)?\s*shares?\W*$",
    re.IGNORECASE,
)
_SHARE_MONEY = re.compile(
    r"\b(?:capital|premium|proceeds|purchases?|repurchases?|buy-?\s?backs?|payments?|value"
    r"|application|cost|price|equity|based|compensation|expenses?|reserves?|issue of"
    r"|(?:profits?|loss(?:es)?|income))\b",
    re.IGNORECASE,
)
#: Rows that are not amounts of money at all, so a scale for amounts does not reach them.
_NOT_MONEY = re.compile(
    r"\bratios?\b|\bpercentages?\b|%|\b(?:number|no\.|nos\.)\s+of\b"
    r"|\b(?:face|par|nominal)\s+value\b",
    re.IGNORECASE,
)
_FILLER = {"data", "amount", "information", "figure", "and", "the", "for", "or"}


def covers(scale: Scale, label: str) -> tuple[bool, bool]:
    """Whether the header's scale applies to the row ``label``, and whether its currency does."""
    label = tidy(label)
    left_out = " ".join(scale.exceptions)
    per_share = bool(_PER_SHARE.search(label))
    if scale.multiplier > 1 and _UNDER_HEADING.fullmatch(label):
        raise AmbiguousAmount(
            f"{label!r} is usually earnings per share or a number of shares: "
            "pass the heading above it as part of the label"
        )
    if per_share:
        # "except share data" is meant to cover per share data too.
        if _PER_SHARE.search(left_out) or re.search(r"\bshares?\b", left_out, re.IGNORECASE):
            return False, True
        if scale.multiplier > 1:
            raise AmbiguousAmount(
                f"{label!r} is a per share figure and the header {scale.text!r} does not say "
                "whether its scale covers those"
            )
        return True, True
    if not left_out:
        return _money_row(scale, label)
    if _SHARES.search(_PER_SHARE.sub(" ", left_out)) and _SHARES.search(label):
        if _SHARE_MONEY.search(label) and not _SHARE_COUNT.search(label):
            return _money_row(scale, label)
        if _SHARE_COUNT.search(label):
            return False, False
        raise AmbiguousAmount(
            f"{label!r} may be a number of shares, which the header {scale.text!r} leaves out"
        )
    words = _stems(label)
    for phrase in re.split(r",|&|\band\b", _PER_SHARE.sub(" ", left_out).lower()):
        needed = _stems(phrase) - _FILLER - {"share"}
        if needed and needed <= words:
            return False, False
    return _money_row(scale, label)


def _money_row(scale: Scale, label: str) -> tuple[bool, bool]:
    if scale.multiplier > 1 and _NOT_MONEY.search(label):
        raise AmbiguousAmount(
            f"{label!r} is not an amount of money, or is one of a single share: the scale in "
            f"{scale.text!r} may not reach it"
        )
    return True, True


def _stems(text: str) -> set[str]:
    """The words, with a plural "s" off, so "ratios" covers "Current ratio"."""
    return {w[:-1] if len(w) > 3 and w.endswith("s") else w
            for w in re.findall(r"[a-z]+", text.lower())}
