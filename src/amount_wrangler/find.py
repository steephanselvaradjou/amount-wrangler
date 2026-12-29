"""The amounts inside a longer text, and where each one is.

A pattern finds the numbers. From each number the words around it are taken in for as long as they
belong to an amount, and the piece is then read by :func:`diagnose`, so that a text and a single
amount cannot be read in two ways. What was taken in and cannot be read is reported, not dropped.
"""

from __future__ import annotations

import re
from collections.abc import Iterator
from dataclasses import dataclass, replace

from .header import _slip
from .parse import Diagnostic, diagnose
from .types import Amount, Basis
from .vocab import (
    _NAMED,
    _RAND,
    MARKS,
    SCALE_LETTERS,
    SCALE_WORDS,
    UNIT_LETTERS,
    UNSURE,
    currency_of,
)

__all__ = ["Found", "find_amounts"]

_GAP = r"[^\S\n]{0,3}\n?[^\S\n]{0,3}"
_NUMBER = re.compile(
    r"[1-9][0-9]{0,2}(?:([ '’\u00a0\u202f\u2009])[0-9]{3}(?![0-9]|-[A-Za-z]))"
    r"(?:\1[0-9]{3}(?![0-9]|-[A-Za-z]))*"  # "a $800 364-day loan" holds two numbers
    r"(?:[.,][0-9]+)?"
    r"|\.?[0-9][0-9.,]*"
)
#: A currency before a number. Words such as "dollars" come after it.
_BEFORE = re.compile(
    rf"(?:\bU\.\s?S\.\s?\$|\b(?:US|HK|NZ|NT)\s\$|{MARKS}|T€|(?<![A-Za-z])(?:[A-Z]{{3,4}}|[A-Z]{{1,3}}\$"
    r"|R[Ss]\.?|rs\.?|kr\.?|Kr\.?|RM|Rp|KSh|Ksh|R|usd|inr|eur|gbp))[^\S\n]{0,3}$"
)
_SIGN = re.compile(r"(?:^|(?<=[\s(\[:=]))[-−–+][^\S\n]?$|[~≈∼][^\S\n]?$")
#: The sign of "€ -640k" and "₹~5 Cr".
_SIGN_INSIDE = re.compile(r"[-−–~≈][^\S\n]?$")
_ABOUT_AFTER = re.compile(r"\s?\(?approx(?:imately)?\b\.?\)?", re.IGNORECASE)
_WORD = re.compile(rf"({_GAP})([dD]['’](?=\w)|[^\W\d_]+\.?|{MARKS}|%|/[-=])")
_NAMED_AFTER = re.compile(
    rf"{_GAP}(?:U\.\s?S\.\s?dollars?|" + "|".join(n.replace(" ", r"\s+") for n in _NAMED) + r")\b",
    re.IGNORECASE,
)
#: Scales of other languages, which may be two words and may lead on to a currency.
_FOREIGN_SCALE = (
    r"(?:milliers|migliaia|milion[ei]|miliard[oi]|miles(?=\s+de\b)|mil(?=\s+mil)|millones|millón|billones"
    r"|milhares|milhões|milhão|bilhões|tys\b\.?|tysi[ąaęe]c\w*|milion(?:y|ów)|miliard(?:y|ów)|tusen|miljoner"
    r"|miljarder|millioner|milliarder|[tm]kr|mdkr|milj\b\.?|duizend|miljoen|miljard|tuhatta|miljoonaa"
    r"|miljardia|[tmk](?:eur|chf|sek|nok|dkk|usd)|(?:millions?|milliards?|billions?)(?=\s+(?:de\s|d['’]))|mill\b\.?|mia\b\.?"
    r"|m[rd]?ds?\b\.?(?=\s?€))"
)
_FOREIGN = re.compile(
    rf"{_GAP}\b{_FOREIGN_SCALE}(?!\w)(?:\s(?:de|di)\b)?(?:\s{_FOREIGN_SCALE}(?!\w)(?:\s(?:de|di)\b)?)?"
    r"(?:\s?(?:d['’]euros?|euros?|euroa|reais|kronor|kroner|kr|zł(?:otych)?|€|\$|dollars|dólares|dollari"
    r"|EUR|NOK|SEK|DKK|PLN|USD)(?!\w))?",
    re.IGNORECASE,
)
#: The next part of "1 crore 25 lakh".
_PART = re.compile(
    rf"{_GAP}[0-9][0-9.,]*{_GAP}(crores?|cr|lakhs?|l|million|thousand|k)\b", re.IGNORECASE
)
_TWO_WORDS = re.compile(rf"{_GAP}(?:per\s+cent|basis\s+points?)\b", re.IGNORECASE)
_APPROXIMATE = re.compile(
    r"(?<!\w)(?:approx\.?|approximately|about|around|roughly|nearly|almost|circa|ca\.)\s{1,3}$",
    re.IGNORECASE,
)
#: Words that make what follows a limit and not the amount itself.
_LIMIT = re.compile(
    r"(?<!\w)(over|above|under|below|exceed(?:s|ed|ing)?|beyond|up\s?to|at\s(?:least|most)"
    r"|(?:(?:no|not)\s)?(?:more|less|fewer|greater|higher|lower)\sthan"
    r"|(?:minimum|maximum|min\.?|max\.?)(?:\sof)?|[<>≤≥]=?)\s{0,3}$",
    re.IGNORECASE,
)
_LIMIT_AFTER = re.compile(
    r"(?:\s?\+(?!\s?[0-9])|\s(?:or|and)\s(?:more|less|above|over|below|under|fewer|higher|lower)\b)",
    re.IGNORECASE,
)
_RATE_AFTER = re.compile(
    r"\s{0,2}/\s?[^\W\d_]{2,}|\s{1,3}(?:per|a|an|each)\s+(?!cent\b)(?:\w+\s){0,2}?"
    r"(?:share|unit|year|month|week|day|hour|annum|head|person|user|customer|employee|tonne|ton|kg|km"
    r"|mile|barrel|litre|liter|piece|item|sq|square)\b",
    re.IGNORECASE,
)
_JOIN = re.compile(rf"({_GAP})(-|–|—|to|and)({_GAP})(?=[-−]?\S)")
_BETWEEN = re.compile(r"\b(between|from)\s{1,3}$", re.IGNORECASE)
_YEAR = re.compile(r"(?:19|20)[0-9]{2}")
#: Money that parse_amount does not know, or not under this name: "5 million pounds" may be weight.
_UNREAD = {
    "pound", "pounds", "peso", "pesos", "franc", "francs", "lira", "liras", "dirham", "dirhams",
    "riyal", "riyals", "shekel", "shekels", "taka", "crowns",
}
#: Units that come with no scale: reported, since parse_amount does not know them either.
_SMALL = {"cents", "pence", "paise", "percentage"}
_NUMERALS = (
    r"(?:one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen"
    r"|sixteen|seventeen|eighteen|nineteen|twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety"
    r"|half|quarter|dozen|hundred|couple\sof)"
)
#: "five crore", "two and a half million dollars": said to be there, but not read.
_IN_WORDS = re.compile(
    rf"\b(?:an?\s+)?{_NUMERALS}(?:(?:\s+|-)(?:and\s+)?(?:an?\s+)?{_NUMERALS}){{0,8}}(?:\s+an?)?\s+"
    r"(?:thousand|lakhs?|million|crores?|billion|trillion|per\s?cent|percent)\b"
    r"(?:\s+(?:US\s+)?(?:dollars|euros?|rupees|pounds|yen))?"
    r"|\ban?\s+(?:hundred\s+)?(?:thousand|lakh|million|crore|billion|trillion)\b"
    r"(?:\s+(?:US\s+)?(?:dollars|euros?|rupees|pounds|yen))?",
    re.IGNORECASE,
)


@dataclass(frozen=True, slots=True)
class Found:
    """One amount in a text: ``text[start:end]`` is how it was written."""

    text: str
    start: int
    end: int
    #: What :func:`diagnose` says about it: the amount, or why it has none.
    reading: Diagnostic
    #: The word that makes it a limit, as in "over 5 crore". The amount is that limit.
    limit: str = ""

    @property
    def amount(self) -> Amount | None:
        return self.reading.amount


@dataclass(slots=True)
class _Piece:
    """A number and what belongs to it, by its place in the text."""

    start: int
    end: int
    digits: str
    #: Whether a currency, a scale and a percent sign were written with it.
    before: bool = False
    after: bool = False
    scale: bool = False
    percent: bool = False
    #: A lone letter for a scale, and whether a space stands before it.
    letter: str = ""
    apart: bool = False

    @property
    def counts(self) -> bool:
        return self.before or self.after or self.scale or self.percent


def find_amounts(
    text: str,
    *,
    basis: Basis | str | None = None,
    default_currency: str | None = None,
    decimal_mark: str | None = None,
    cr: str | None = None,
    plain_numbers: bool = False,
) -> list[Found]:
    """Every amount in ``text``, in order: its place, and what it says or why that is unclear.

    An amount is a number with a currency, a scale or a percent sign. A plain number is none,
    and neither is a date, a period or part of a code. ``plain_numbers=True`` gives plain numbers
    too, the numbers of dates among them.

    Words that change what is said stay outside the amount, and are reported with it: ``about``
    makes it approximate, ``over`` sets ``limit`` and adds a note, and ``per share`` adds one.
    Brackets around an amount do not make it negative, as they do in a table. Amounts written in
    words, such as ``five million``, are found and refused. "From $5 to $7 million" is a range, and
    "from $5 million to $7 million" gives two amounts, since it may be a change.

    The other settings are those of :func:`parse_amount`.
    """
    if not isinstance(text, str):
        raise TypeError(f"find_amounts reads text, not {type(text).__name__}")
    settings = {
        "basis": basis and Basis(basis).value, "default_currency": default_currency,
        "decimal_mark": decimal_mark, "cr": cr,
    }
    diagnose("1", **settings)  # a wrong setting raises, whether or not there are amounts
    found = [_read(text, piece, lead, settings) for piece, lead in _pieces(text, plain_numbers)]
    taken = [(f.start, f.end) for f in found]
    for words in _IN_WORDS.finditer(text):
        if not any(start < words.end() and words.start() < end for start, end in taken):
            reason = 'amounts in words are not read: write it in digits, as in "5 million"'
            reading = Diagnostic(words.group(), "refused", reason=reason)
            found.append(Found(words.group(), words.start(), words.end(), reading))
    return sorted(found, key=lambda f: f.start)


def _pieces(text: str, plain: bool) -> Iterator[tuple[_Piece, str]]:
    """Each amount, with a word before it that is needed to read it."""
    held: _Piece | None = None
    at = 0
    while True:
        piece = held or _next(text, at)
        held = None
        if piece is None:
            return
        at = piece.end
        lead = _BETWEEN.search(text, max(piece.start - 12, 0), piece.start)
        word = lead[1].lower() if lead else ""
        join = _JOIN.match(text, piece.end)
        if join:
            second = _next(text, join.end(), join.end())
            if second is not None and _is_range(piece, second, join, word):
                piece.end, piece.scale = second.end, True
                at = piece.end
                yield piece, "between " if join[2] == "and" else ""
                continue
            held = second
        if piece.counts or plain:
            yield piece, ""


def _is_range(first: _Piece, second: _Piece, join: re.Match[str], word: str) -> bool:
    if first.counts and first.percent is not second.percent:
        return False
    if second.before and not first.before:
        return False  # "Item 5 - $10 million"
    if not second.counts:
        # "$1,500-2,500", and not "$5 million - 10 customers"
        return first.before and not first.scale and join[2] in "-–—" and not (
            _YEAR.fullmatch(second.digits)
        )
    if join[2] == "and":
        return word == "between"
    spaced = bool(join[1] or join[3])
    if spaced and not first.counts and _YEAR.fullmatch(first.digits):
        return False  # "in 2024 - 5 million"
    if join[2] == "to":
        # "rose $2 million to $5 million" gives two amounts, "$2 to $5 million" is one range.
        return not (first.scale or first.percent) and (second.scale or second.percent)
    return bool(join[1]) is bool(join[3])


def _next(text: str, at: int, only: int | None = None) -> _Piece | None:
    """The first amount or plain number from ``at`` on. ``only``: it has to start there."""
    place = at
    while True:
        number = _NUMBER.search(text, place)
        if number is None or (only is not None and number.start() > only + 8):
            return None
        place = number.end()
        written = number.group().rstrip(".,")
        start, before = _before(text, number.start(), at)
        if start is None or (only is not None and start != only):
            if only is not None:
                return None
            # The rest of "A2500K" is the same code.
            glued = re.compile(r"\w*").match(text, place)
            place = glued.end() if glued else place
            continue
        end = number.start() + len(written)
        if start > at and text[start - 1] == "(" and text[end:end + 1] == ")":
            # "$(5.2) million" and "($5.2) million", where the brackets say it is negative.
            opened, money = _before(text, start - 1, at)
            scale = _WORD.match(text, end + 1)
            word = scale[2].rstrip(".").lower() if scale else ""
            if opened is not None and not (money and before) and (
                money or (len(word) > 1 and word in SCALE_WORDS)
            ):
                start, end, before = opened, end + 1, money or before
        piece = _Piece(start, end, written, before=before)
        if len(written) == len(number.group()) or end > number.end():
            _after(text, piece)
        return piece


def _before(text: str, at: int, floor: int) -> tuple[int | None, bool]:
    """Where the amount starts, and whether a currency is before it. None: part of a code."""
    window = text[max(at - 12, floor):at]
    start, money = at, False
    inside = _SIGN_INSIDE.search(window)
    if inside and _mark_before(window[: inside.start()], text[at:at + 1]):
        start -= len(window) - inside.start()
        window = window[: inside.start()]
    for _ in range(2):  # "USD $5"
        mark = _mark_before(window, text[at:at + 40])
        if mark is None:
            break
        money = True
        start -= len(window) - mark.start()
        window = window[: mark.start()]
    if start and re.fullmatch(r"\w", text[start - 1]) and start > floor:
        return None, False
    if re.search(r"\w[-/.:]$", text[max(start - 2, floor):start]) and not money:
        return None, False
    sign = _SIGN.search(text, max(start - 3, floor), start)
    if sign and (start - 1 >= floor):
        start = sign.start()
    return start, money


def _mark_before(window: str, number: str) -> re.Match[str] | None:
    mark = _BEFORE.search(window)
    if mark is None or currency_of(re.sub(r"[\s.]", "", mark.group())):
        return mark
    # "R12 500" is in rand, "R2" the second row.
    return mark if _RAND.match(mark.group().lstrip() + number) else None


def _is_scale(word: str) -> bool:
    return word.lower() in SCALE_WORDS or word in SCALE_LETTERS or word in UNIT_LETTERS


def _exponent(word: str) -> int:
    return SCALE_WORDS.get(word.lower()) or (5 if word in "Ll" else 0)


def _is_money(word: str) -> bool:
    """A currency after a number. Codes in small letters are often words: "cad", "try"."""
    known = bool(currency_of(word))
    return known and (word.isupper() or not word.isascii() or len(word) != 3
                      or word in ("usd", "eur", "gbp", "inr", "yen"))


def _after(text: str, piece: _Piece) -> None:
    """Take in the scale, percent sign and currency after the number."""
    end = piece.end
    scales = 0
    for _ in range(8):
        named = _NAMED_AFTER.match(text, end)
        if named:
            piece.end, piece.after = named.end(), True
            return
        foreign = _FOREIGN.match(text, end)
        if foreign and not scales:
            piece.end, piece.scale = foreign.end(), True
            return
        word = _WORD.match(text, end)
        if word is None:
            return
        name, bare = word[2], word[2].rstrip(".")
        glued = not word[1]
        follows = text[word.end():word.end() + 2]
        if name in ("/-", "/="):
            piece.end = word.end()
            return
        if name == "%" or bare.lower() in ("percent", "pct", "bps", "bp"):
            if not piece.scale:  # "₹12%" is refused
                piece.end, piece.percent = word.start(2) + len(bare), True
            return
        if bare.lower() in ("per", "basis"):
            whole = _TWO_WORDS.match(text, end)
            if whole and not piece.scale and not piece.before:
                piece.end, piece.percent = whole.end(), True
            return
        letter = len(bare) == 1 or bare == "MM"
        if follows[:1].isalnum():
            if glued and piece.before:  # "$5m2"
                piece.end = word.end() + len(follows)
            return  # "Rule 10b5-1", "20 M66 miners"
        if _is_scale(bare) and scales < 2 and not (
            # "5 T-shirts", "5 M&M's"
            letter and (re.match(r"[-&'’][^\W\d_]", follows) or (scales and not glued))
        ):
            if letter:
                piece.letter, piece.apart = bare, not glued
            scales += 1
            piece.scale = True
            piece.end = end = word.start(2) + len(bare)
            # "Mio. €": the full stop belongs to it if the amount goes on.
            end += name.endswith(".") and bool(_WORD.match(text, word.end()))
            size = _exponent(bare)
            while (part := _PART.match(text, end)) and _exponent(part[1]) < size:
                piece.end = end = part.end()
                size = _exponent(part[1])
            continue
        if _is_money(bare) or bare in ("€", "$"):
            sign = not bare.isalpha() and piece.before
            if not sign and not _belongs_to_next(text, word.end()):
                piece.end, piece.after = word.start(2) + len(bare), True
            return
        low = bare.lower()
        doubtful = low in UNSURE | {"mi", "dr", "debit"} or _slip(bare) or low in _UNREAD | _SMALL
        if low not in _SMALL | {"mil", "bil", "tril"} and not _slip(bare):
            doubtful = doubtful and piece.counts
        if doubtful or (glued and piece.before):
            # "$5 mil", "5 million pounds" and "$5x": without the word, the amount would be wrong.
            piece.end, piece.scale = word.start(2) + len(bare), True
        return


def _belongs_to_next(text: str, at: int) -> bool:
    """Whether the currency that ends here stands before another number: "in 2025 USD 5 million"."""
    number = re.compile(r"[^\S\n]?[0-9][0-9.,]*").match(text, at)
    if not number:
        return False
    # In "500 USD 200 EUR" each comes after its number.
    word = _WORD.match(text, number.end())
    return not (word and _is_money(word[2].rstrip(".")))


def _read(text: str, piece: _Piece, lead: str, settings: dict[str, str | None]) -> Found:
    written = text[piece.start:piece.end]
    near = text[max(piece.start - 40, 0):piece.start]
    about = _APPROXIMATE.search(near)
    if about:
        near = near[: about.start()]
    limit = _LIMIT.search(near)
    about = about or _ABOUT_AFTER.match(text, piece.end)
    reading = diagnose(f"{'about ' if about else ''}{lead}{_spaces(written)}", **settings)

    money = piece.before or piece.after or settings["default_currency"]
    if piece.letter and piece.apart and not money and reading.amount is not None:
        reading = Diagnostic(
            written, "unclear", readings=(f"{reading.amount.low:f}", piece.digits),
            reason=f"{piece.letter!r} in {written!r} may be a scale or a word of its own",
        )
    notes = []
    if piece.letter and not money and not piece.percent:
        notes.append(f"{piece.letter!r} was taken as a scale; no currency says that this is money")
    after = _LIMIT_AFTER.match(text, piece.end)
    word = " ".join(limit[1].split()) if limit else after.group().strip() if after else ""
    if word:
        notes.append(f"{word!r} makes this a limit, not the amount itself")
    rate = _RATE_AFTER.match(text, piece.end)
    if rate:
        notes.append(f"{' '.join(rate.group().split())!r} after it makes this a rate")
    around = text[max(piece.start - 1, 0):piece.start] + text[piece.end:piece.end + 1]
    if around == "()" and not piece.scale and not piece.percent:
        notes.append("it is in brackets, which in accounts make an amount negative")
    return Found(written, piece.start, piece.end, _with(reading, written, notes), word)


def _with(reading: Diagnostic, written: str, notes: list[str]) -> Diagnostic:
    if reading.amount is None:
        return replace(reading, text=written)
    amount = replace(
        reading.amount, text=written, notes=(*reading.amount.notes, *notes),
        confidence=min(reading.amount.confidence, 0.8 if notes else 1.0),
    )
    status = "assumed" if notes else reading.status
    return Diagnostic(written, status, amount, notes=amount.notes)


def _spaces(written: str) -> str:
    return re.sub(r"[^\S\u00a0\u202f\u2009]+", " ", written)
