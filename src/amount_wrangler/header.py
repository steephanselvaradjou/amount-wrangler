"""What a table header or note says about scale: ``(US$ in millions)``, ``£'000``, ``₹ crore``."""

from __future__ import annotations

import re
from functools import lru_cache

from .languages import unit_in_english
from .rows import names_money
from .types import AmbiguousAmount, Scale
from .vocab import (
    CODES,
    CONTINENTAL,
    FOREIGN,
    MARKS,
    SCALE_LETTERS,
    SCALE_WORDS,
    STACKED,
    UNIT_LETTERS,
    UNSURE,
    currency_of,
    stacked,
    tidy,
)

__all__ = ["detect_scale", "continental"]

_MAX_LENGTH = 2000

_TOKEN = re.compile(
    # '000, 000s, 00,000 and '000,000: the zeros that were left off. Their commas are gone by now.
    r"(?P<zeros>(?<![0-9])(?<![0-9][.,])'?\s?0{2,}(?:'?s\b)?(?![0-9]|[.,][0-9]))"
    # "x 1,000", "1000s", and "1,000" after "in".
    r"|(?P<times>(?:(?<![A-Za-z])x|[×*])\s?'?100+(?![0-9]|[.,][0-9])"
    r"|(?<![0-9])(?<![0-9][.,])100+'?s\b"
    r"|(?<=\bin\s)100+(?:'?s\b|(?=\s*(?:[);:,]|$))))"
    rf"|(?P<cur>{MARKS})"
    r"|(?P<badcur>(?<![A-Za-z])[A-Z]{1,3}\$)"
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
#: The scales of "in 100 million yen" and "$1m".
_ONE = {**SCALE_WORDS, "m": 6, "mm": 6, "b": 9}
#: After "₹ in", these say the numbers are written out in full.
_IN_FULL = {"full", "units", "unit", "actuals", "actual", "absolute", "whole", "figures"}
_COUNTS = {
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "tens",
    "eleven", "twelve", "fifteen", "twenty", "thirty", "forty", "fifty", "sixty", "seventy",
    "eighty", "ninety", "hundred", "hundreds", "million", "millions", "crore", "crores", "lakh",
    "lakhs", "thousand", "thousands",
}
#: "Dollars in millions, shares in thousands": the second is for rows that count shares.
_SHARES_IN = re.compile(
    r"[;,]?\s*(?:\band\s+)?(?:\bthe\s+)?(?:\bnumber\s+of\s+)?\b(?:common\s+|ordinary\s+)?shares"
    r"(?:\s+(?:data|amounts?|are|is|stated|outstanding|which|reflected))*\s+in\s+"
    r"(?:thousands|millions|billions)\b",
    re.IGNORECASE,
)
#: Row markers and the sums made of them, "(f)" and "[(a)/(b)]": "(b)" is not billions.
_MARKERS = re.compile(r"^\s*\(?[a-z]\)\s+(?=\w)|\([a-z]\)(?:\s*[-+/*x]\s*\([a-z]\))+")


#: Words that may stand in a clause that says nothing but the unit: "Unit: 100 million yen".
_IN_UNIT = {"in", "unit", "units", "expressed", "stated", "presented", "reported"}
_AROUND_UNIT = {
    "of", "all", "are", "amount", "amounts", "figure", "figures", "value", "values", "the",
}
#: What may follow a currency at the end of a header and is no unit: "INR audited".
_NO_UNIT = {
    "only", "each", "equivalent", "terms", "basis", "audited", "unaudited", "restated", "reported",
    "adjusted", "actual", "actuals", "forecast", "estimated", "estimate", "average", "nominal",
    "real", "constant", "local", "per", "rate", "change", "variance", "year", "month", "quarter",
    "margin", "margins", "mix", "increase", "decrease",
}
#: 1,000 and 000,000, whose commas would look like the commas of a sentence.
_ROUND = re.compile(r"(?<![0-9])(?<![0-9][.,])(?:10{0,2}|0{2,3})(?:,0{2,3})+(?![0-9]|[.,][0-9])")
#: Spellings that are one slip away from a scale, and are words of their own.
_NOT_SLIPS = {
    "billing", "billings", "billiton", "bullion", "balloon", "balloons", "mission", "missions",
    "minion", "minions", "milling", "milton", "mellon", "pillion", "mullion", "core", "cores",
    "crowe", "chore", "chores", "lake", "lakes",
}
#: Scale names without their vowels, as in "Lkhs", "thsnds" and "blns".
_CLIPPED = {"thsnd", "thnd", "mln", "bln", "trln", "lkh", "lk", "lack", "mn",
            "bn"}
_PLURAL = re.compile(r"(?<![\w&.'])(?:k|m|mm|mn|bn|cr)'s\b", re.IGNORECASE)
#: Powers of ten and number formats: "$ 10^6", "€ 10³", "$ 1e6", "$0,000", "$ 000.0".
_POWER = re.compile(
    r"(?<![0-9.,])10\s?(?:\^|\*\*)\s?[0-9]|(?<![0-9.,])10[²³⁴-⁹]|(?<![A-Za-z0-9.,])(?:e|1[eE])[3-9]\b"
    r"|(?<![0-9.,])0,000(?![0-9,])|(?<![0-9.,])000\.0"
)
#: Of the scales not read, those that are also the name of a column: "Bill ($)", "MD ($)".
_NAMES = {"bill", "mill", "mills", "man", "md", "arab"}
_BREAKS = ("", "(", ")", "[", "]", ",", ";", ":", "-", "|")
_SCALE_NAMES = ("thousand", "thousands", "million", "millions", "billion", "billions", "trillion",
                "trillions", "crore", "crores", "lakh", "lakhs")


def continental(text: str) -> bool:
    """Whether the scale is in a language that writes a decimal comma: ``Mio. €``, ``TEUR``."""
    words = re.findall(r"[A-Za-z]+", unit_in_english(tidy(text)))
    return any(word.lower() in CONTINENTAL for word in words)


@lru_cache(maxsize=4096)
def _slip(word: str) -> bool:
    """Whether ``word`` is a scale misspelt: "Millon", "Lkhs"."""
    word = word.lower()
    if len(word) < 3 or word in _NOT_SLIPS or word in SCALE_WORDS:
        return False
    if re.sub(r"(.)\1", r"\1", word).rstrip("s") in _CLIPPED:
        return True
    for name in _SCALE_NAMES:
        long = len(name) > 6
        if word[0] != name[0] and not long:
            continue
        # Another first letter, or none, only one slip away: "illions".
        slips = 2 if long and word[0] == name[0] else 1
        if (
            abs(len(word) - len(name)) <= slips and len(set(name) - set(word)) <= slips
            and _distance(word, name) <= slips
        ):
            return True
    return False


def _distance(a: str, b: str) -> int:
    """How many letters to add, drop, change or swap with the next one to get ``b`` from ``a``."""
    before: list[int] = []
    row = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        now = [i]
        for j, y in enumerate(b, 1):
            cost = min(row[j] + 1, now[-1] + 1, row[j - 1] + (x != y))
            if i > 1 and j > 1 and x == b[j - 2] and y == a[i - 2]:
                cost = min(cost, before[j - 2] + 1)
            now.append(cost)
        before, row = row, now
    return row[-1]


def _states(text: str) -> bool:
    """Whether ``text`` states a scale, or tries to."""
    try:
        found = _scan(text, text)
    except AmbiguousAmount:
        return True
    return found is not None and found[0] > 0


def _exceptions(main: str) -> tuple[str, tuple[str, ...]]:
    """The header without what it leaves out, and what that is."""
    cut = _EXCEPT.search(main)
    if not cut:
        return main, ()
    before, after = main[: cut.start()], main[cut.end():]
    scales: list[str] = []
    if not _states(before):
        # "Revenue excluding GST (₹ in crore)", "Sales excluding VAT - £m", "excluding GST in ₹
        # crore": the scale comes after what is left out, and is not part of it.
        def take(found: re.Match[str]) -> str:
            if not _states(found.group(1)):
                return found.group()
            scales.append(found.group(1))
            return " "

        for clause in (r"[(\[]([^()\[\]]*)[)\]]?", r"\s-\s([^,;]*)", r"\b(in\s[^,;)]*)"):
            after = re.sub(clause, take, after)
    rest = re.split(r"[);:|]", after, maxsplit=1)
    # "All amounts, except per share data, in ₹ crore": the scale comes after.
    first, *others = rest[0].split(",")
    scales += [part for part in others if _RESUMES.match(part)]
    left_out = ",".join([first, *(part for part in others if part not in scales)]).strip(" ,.:")
    main = " ".join([before, *(f"( {s} )" for s in scales), *(f") {part}" for part in rest[1:])])
    short = any(_short(("word", part.strip())) for part in left_out.split(","))
    if (short or _states(left_out)) and not _states(main):
        raise AmbiguousAmount(
            f"{left_out!r} is left out, and has the only scale: write the scale first, as in "
            '"(US$ in millions) excluding tax"'
        )
    return main, (left_out,) if left_out else ()


def detect_scale(text: str) -> Scale | None:
    """The scale and currency ``text`` states, or None if it states neither.

    Raises :class:`AmbiguousAmount` if it states two that disagree, or one that may not be a
    scale at all, as in ``Balance (Cr)``.
    """
    if not isinstance(text, str):
        raise TypeError(f"detect_scale reads text, not {type(text).__name__}")
    if len(text) > _MAX_LENGTH:
        raise AmbiguousAmount(f"too long for one header ({len(text)} characters)")
    plural = _PLURAL.search(tidy(text)) or _POWER.search(text)
    if plural:
        raise AmbiguousAmount(f"{text!r} states a unit that is not understood: {plural.group()!r}")
    # £'m is £m; '000 keeps its mark.
    main = re.sub(r"(?<![a-z0-9])'(?=[A-Za-z])", "", unit_in_english(tidy(text)))
    main = _ROUND.sub(lambda m: m.group().replace(",", ""), main)
    main = _UNLESS.sub(" ", _MARKERS.sub(" ", main))
    shares = _SHARES_IN.search(main)
    if shares:
        rest = main[: shares.start()] + main[shares.end():]
        if _states(rest):
            main = rest
        else:
            shares = None  # "Shares in thousands" and nothing else: the column counts shares
    main, exceptions = _exceptions(main)
    if shares:
        exceptions += (re.sub(r"^\W*(?:and\s+)?", "", shares.group()),)
    found = _scan(main, text)
    if found is None:
        return None
    places, options = found
    return Scale(
        10 ** places, options[0] if len(options) == 1 else None,
        options if len(options) > 1 else (), exceptions, text,
    )


def _scan(main: str, text: str) -> tuple[int, tuple[str, ...]] | None:
    """The power of ten and the currencies ``main`` states, or None if it states neither."""
    tokens = _join(_split_glued([(str(m.lastgroup), m.group()) for m in _TOKEN.finditer(main)]))
    foreign = FOREIGN.search(main)
    if foreign:
        raise _not_understood(text, " ".join(foreign.group().split()))
    money = any(_is_currency(token) for token in tokens)
    counted = _counted_unit(main, text)
    places: dict[int, str] = {}
    options: tuple[str, ...] = ()
    doubtful: str | None = None
    i = 0
    #: Set where a unit is stated but not understood. Taking it as "no scale" would be a
    #: silent error of the size of the scale.
    unread: str | None = None
    unless_scaled: str | None = None
    #: Whether a currency stands anywhere but at an amount: "costs were $950 million" says nothing
    #: about the figures below it.
    stated = False
    while i < len(tokens):
        kind, word = tokens[i][0], tokens[i][1].rstrip(".")
        previous = tokens[i - 1] if i else ("", "")
        found = currency_of(tokens[i][1]) if kind in ("cur", "word") else ()
        if kind == "badcur":
            # USD$ says it twice; "IN$" is a word; B$ and others are dollars not known here.
            found = currency_of(word[:-1]) or (currency_of("$") if word == "IN$" else ())
            unread = unread if found else word
        if found:
            shared = tuple(c for c in options if c in found) if options else found
            if not shared:
                raise AmbiguousAmount(f"{text!r} names two currencies: which one applies here?")
            options = shared
            next_kind = [kind for kind, sign in tokens[i + 1:i + 3] if sign != "."][:1]  # "$.01"
            in_amount = "num" in (previous[0], *next_kind) or (
                previous[1].lower().rstrip(".") in _STRONG and i > 1 and tokens[i - 2][0] == "num"
            )
            stated = stated or not in_amount
            i += 1
            continue
        if kind == "word":
            step, power, weak = _scale_at(tokens, i)
            after = i + max(step, 1)
            following = tokens[after][1] if after < len(tokens) else ""
            before = previous[1].lower().rstrip(".")
            if not step:
                beside = _is_currency(previous) or _is_currency(("", following)) or (
                    previous[1] == "(" and i > 1 and _is_currency(tokens[i - 2])
                )
                alone = previous[1] in _BREAKS and (
                    following in _BREAKS or (
                        following == "of" and after + 1 < len(tokens)
                        and _is_currency(tokens[after + 1])
                    )
                )
                if _slip(word):
                    unread = word  # ₹ Millon
                elif alone and money and word.lower() in (UNSURE if i else UNSURE - _NAMES):
                    unread = word  # Revenue ($), mil
                elif word.lower() in UNSURE and (beside or before == "in"):
                    unread = word  # $ mil
                elif before == "in" and i > 1 and _is_currency(tokens[i - 2]):
                    if word.lower() not in _IN_FULL:
                        unless_scaled = word  # not "Dollars in tables in millions"
                elif (
                    _is_currency(previous) and following == ")" and tokens[i - 2][1] == "("
                    and word.lower() not in _IN_FULL | {"only", "net", "gross", "each"}
                ):
                    unread = word  # (₹ Lkhs)
            elif previous[0] == "num":
                # "above ₹10 lakh" is an amount; "₹ in 100 crore" is a scale nobody else uses.
                if counted is None and i > 1 and tokens[i - 2][1].lower() == "in":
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
            elif before == "of" and i > 1 and tokens[i - 2][1].lower() in _COUNTS:
                unread = f"{tokens[i - 2][1]} of {word}"
            elif any(t[1].lower() == "nearest" for t in tokens[max(i - 2, 0):i]):
                # The figures may be cut to thousands, or written out and only rounded to them.
                doubtful = word
            elif not weak or _is_currency(previous):
                places[power] = word
            elif _is_currency(("", following)) and word not in ("T", "t", "L", "l"):
                places[power] = word  # k€, M USD
            elif _is_currency(("", following)):
                unread = word
            elif (options and (before in ("in", "") or (before == "(" and word[:2] in _CR))) or (
                before == "in" and word not in UNIT_LETTERS
            ):
                places[power] = word
            elif money and previous[1] in _BREAKS and following in _BREAKS and word != "B":
                doubtful = word  # Revenue ($) m
            elif before == "in" or (
                before == "(" and following == ")" and word != "B"
            ) or len(tokens) == step:
                doubtful = word
            i += max(step, 1)
            continue
        following = tokens[i + 1][1] if i + 1 < len(tokens) else ""
        beyond = tokens[i + 2:i + 3]
        if kind == "times" and following == "of" and not any(map(_is_currency, beyond)):
            doubtful = f"{word.strip()} of"  # "1000s of customers ($)"
        elif kind == "times":
            places[word.count("0")] = word.strip()
        elif kind == "zeros" and word.count("0") > 2 and previous[0] != "num":
            # A bare 000 may be anything: it counts after a currency or "in", or in brackets.
            before = previous[1].lower()
            if word.strip() != "000" or before in ("(", "in", "omitted") or _is_currency(previous):
                places[word.count("0")] = "'" + word.strip().strip("'s")
        i += 1

    words = [t for t in tokens if t[1] not in ("(", ")", "[", "]", ":", ".", ",")]
    if not places and counted is None and len(words) == 2 and _is_currency(words[0]):
        kind, word = words[1][0], words[1][1].rstrip(".").lower()
        if kind == "word" and not _is_currency(words[1]) and not names_money(word) and (
            word not in _NO_UNIT | _IN_FULL | _IN_UNIT | _AROUND_UNIT
        ):
            unread = word  # "₹ Zillions": a header that is all unit
    if counted is not None:
        places = {counted: "the unit"}
    if not places:
        unread = unread or unless_scaled
    if unread:
        raise _not_understood(text, unread)
    if len(places) > 1:
        raise AmbiguousAmount(
            f"{text!r} states more than one scale ({', '.join(places.values())})"
        )
    if doubtful and not places:
        raise AmbiguousAmount(
            f"{doubtful!r} in {text!r} may not be the scale of the figures: "
            "if it is, pass it as a full word, such as \"crore\""
        )
    if not places and not (options and stated):
        return None
    return next(iter(places), 0), options


def _not_understood(text: str, unit: str) -> AmbiguousAmount:
    # The unit may have been put into other words by now: then the header has to do.
    part = f": {unit!r}" if unit in text else ""
    return AmbiguousAmount(f"{text!r} states a unit that is not understood{part}")


def _is_currency(token: tuple[str, str]) -> bool:
    return bool(currency_of(token[1]))


def _counted_unit(main: str, text: str) -> int | None:
    """The power of ten of a unit that is a number: 8 for "in 100 million yen".

    Without "in" or "unit", as in "(100 million yen)" or "RMB 10,000", it may be the unit or an
    amount, so it raises.
    """
    for clause in re.split(r"[()\[\];|]|\s-\s", main):
        tokens = [(str(m.lastgroup), m.group().strip("'. ")) for m in _TOKEN.finditer(clause)]
        numbers = [w for kind, w in tokens if kind == "num"]
        words = [w.lower() for kind, w in tokens if kind == "word" and not currency_of(w)]
        scales = [w for w in words if w in _ONE]
        others = set(words) - set(scales) - _IN_UNIT - _AROUND_UNIT
        if len(numbers) != 1 or len(scales) > 1 or others or not any(
            currency_of(w) for _, w in tokens
        ):
            continue
        number = re.sub(r"[^0-9.]", "", numbers[0])
        places = number.count("0") + (_ONE[scales[0]] if scales else 0)
        if not re.fullmatch(r"10*", number) or places < 3:
            continue  # "(US$ 22 billion)" is an amount: units are powers of ten
        if _IN_UNIT & set(words):
            return places
        raise AmbiguousAmount(
            f"{clause.strip()!r} in {text!r} may be the unit of the figures or an amount: if it is "
            'the unit, write "in" before it, as in "in 100 million yen"'
        )
    return None


def _join(tokens: list[tuple[str, str]]) -> list[tuple[str, str]]:
    """Without what stands between a currency and a short scale: "$-m", "$ (m)", "m of $"."""
    out: list[tuple[str, str]] = []
    for i, token in enumerate(tokens):
        if out and i + 1 < len(tokens):
            after = tokens[i + 1]
            if token[1] in ("-", ",", ".", ":", "'") and _is_currency(out[-1]) and _short(after):
                continue
            closed = i + 2 < len(tokens) and tokens[i + 2][1] == ")"
            if token[1] == "(" and _is_currency(out[-1]) and _short(after) and closed:
                continue
            if token[1].lower() == "of" and _short(out[-1]) and _is_currency(after):
                continue
        out.append(token)
    return out


def _short(token: tuple[str, str]) -> bool:
    word = token[1].rstrip(".")
    return token[0] == "zeros" or word.lower() in ("cr", "k") or (
        word in SCALE_LETTERS or word in UNIT_LETTERS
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
