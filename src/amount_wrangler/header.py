"""What a table header or note says about scale: ``(₹ in crore)``, ``Rs. '000``, ``USD mn``."""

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
    r"\b(?:unless|except\s+(?:where|when|as|if|otherwise))\b[^);|]*", re.IGNORECASE
)
#: "Cr" is not here: alone it may be credit. These are scales wherever they stand.
_STRONG = {w for w in SCALE_WORDS if w not in ("cr", "k")}


def detect_scale(text: str) -> Scale | None:
    """The scale and currency ``text`` states, or None if it states neither.

    Raises :class:`AmbiguousAmount` if it states two that disagree, or one that may not be a
    scale at all, as in ``Balance (Cr)``.
    """
    if not isinstance(text, str):
        raise TypeError(f"detect_scale reads text, not {type(text).__name__}")
    main = _UNLESS.sub(" ", tidy(text))
    exceptions: tuple[str, ...] = ()
    cut = _EXCEPT.search(main)
    if cut:
        rest = re.split(r"[);|]", main[cut.end():], maxsplit=1)
        exceptions = (rest[0].strip(" ,.:"),) if rest[0].strip(" ,.:") else ()
        main = main[: cut.start()] + (" ) " + rest[1] if len(rest) > 1 else "")

    tokens = _split_glued([(str(m.lastgroup), m.group()) for m in _TOKEN.finditer(main)])
    places: dict[int, str] = {}
    options: tuple[str, ...] = ()
    doubtful: str | None = None
    i = 0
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
            # "above ₹10 lakh" is an amount and "per million" a rate; neither is a scale.
            if step and previous[0] != "num" and previous[1].lower() not in ("per", "/", "-"):
                by_currency = previous[0] == "cur" or bool(currency_of(previous[1]))
                after_in = previous[1].lower() == "in"
                if not weak or by_currency:
                    places[power] = word
                elif after_in and (options or word not in UNIT_LETTERS):
                    places[power] = word
                elif after_in or (
                    previous[1] == "(" and tokens[i + step:i + step + 1] == [("other", ")")]
                    and word != "B"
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

    if len(places) > 1:
        raise AmbiguousAmount(
            f"{text!r} states more than one scale ({', '.join(places.values())})"
        )
    if doubtful and not places:
        raise AmbiguousAmount(
            f"{doubtful!r} in {text!r} may not be a scale: "
            "write the full word, or a currency beside it"
        )
    if not places and not options:
        return None
    return Scale(
        10 ** next(iter(places), 0),
        options[0] if len(options) == 1 else None,
        options if len(options) > 1 else (),
        exceptions, text,
    )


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
    if word.lower() in ("cr", "k"):
        return 1, SCALE_WORDS[word.lower()], True
    if word in SCALE_LETTERS:
        return 1, SCALE_LETTERS[word], True
    if word in UNIT_LETTERS:
        return 1, UNIT_LETTERS[word][0], True
    return 0, 0, False


# ---- exceptions ----------------------------------------------------------------------------

_PER_SHARE = re.compile(
    r"\bper[\s-]+(?:[\w.]+[\s-]+){0,3}?(?:shares?|units?|ads|adrs?)\b|\b(?:EPS|DPS|EPU)\b",
    re.IGNORECASE,
)
_SHARES = re.compile(r"(?<!per )(?<!per-)\b(?:shares?|share counts?)\b", re.IGNORECASE)
_SHARE_COUNT = re.compile(
    r"\bshares?\b.*\b(?:outstanding|issued|count)\b|\b(?:number|no\.?|nos\.?)\s+of\b"
    r"|\bweighted\b.*\bshares?\b|^\W*(?:basic|diluted)?\s*shares?\W*$",
    re.IGNORECASE,
)
_SHARE_MONEY = re.compile(
    r"\b(?:capital|premium|proceeds|purchases?|repurchases?|buy-?\s?backs?|payments?|value"
    r"|application|cost|price|equity)\b",
    re.IGNORECASE,
)
_FILLER = {"data", "amounts", "amount", "information", "figures", "and", "the", "for", "or"}


def covers(scale: Scale, label: str) -> tuple[bool, bool]:
    """Whether the header's scale applies to the row ``label``, and whether its currency does."""
    label = tidy(label)
    left_out = " ".join(scale.exceptions)
    per_share = bool(_PER_SHARE.search(label))
    if per_share:
        if _PER_SHARE.search(left_out):
            return False, True
        if scale.multiplier > 1:
            raise AmbiguousAmount(
                f"{label!r} is a per share figure and the header {scale.text!r} does not say "
                "whether its scale covers those"
            )
        return True, True
    if not left_out:
        return True, True
    if _SHARES.search(_PER_SHARE.sub(" ", left_out)) and _SHARES.search(label):
        if _SHARE_MONEY.search(label) and not _SHARE_COUNT.search(label):
            return True, True
        if _SHARE_COUNT.search(label):
            return False, False
        raise AmbiguousAmount(
            f"{label!r} may be a number of shares, which the header {scale.text!r} leaves out"
        )
    words = set(re.findall(r"[a-z]+", label.lower()))
    for phrase in re.split(r",|&|\band\b", _PER_SHARE.sub(" ", left_out).lower()):
        needed = set(re.findall(r"[a-z]+", phrase)) - _FILLER - {"share", "shares"}
        if needed and needed <= words:
            return False, False
    return True, True
