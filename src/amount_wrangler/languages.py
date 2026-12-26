"""Units and row names in other European languages, put into words the other modules know.

``(en milliers d'euros)`` becomes ``(en tsd EUR)``, and ``Résultat par action`` becomes ``Résultat
per share``. The rules for English then apply to both. A scale becomes "tsd", "mio" or "mrd",
which also say that a comma may be a decimal comma.
"""

from __future__ import annotations

import re
from functools import lru_cache

__all__ = ["row_in_english", "unit_in_english"]

_Rules = tuple[tuple[re.Pattern[str], str], ...]


def _rules(*pairs: tuple[str, str]) -> _Rules:
    return tuple((re.compile(pattern, re.IGNORECASE), new) for pattern, new in pairs)


#: A currency beside which "mill." and "mia." have one meaning.
_BESIDE = r"(?:€|\b(?:NOK|SEK|DKK|ISK|EUR|CHF|euros?|kroner)\b|\bkr\b\.?)"
#: Any currency, before or after the 1.000 of "x € 1.000".
_MONEY = r"(?:[€$£₹]|\bRs\b\.?|\b(?:[A-Z]{3}|euros?|kr)\b\.?)"
_NUMBER = r"(?:\s?[0-9][0-9.,\s]*)?"
_END = r"(?=\s*(?:[)\],;:|]|$))"

_FIRST = _rules(
    # In French, "millions" is spelled as in English, and "billion" is 10^12.
    (r"\bmillions\s+(?:de\b|d'(?=[\w€$£]))|(?<=\ben\s)millions\b|(?<=\ben\s)M(?=\s?€)", " mio "),
    (r"\b(?:milliards?|mds?\.?|mrds?\.?)\s+(?:de\b|d'(?=[\w€$£]))", " mrd "),
    (r"\bbillions?\s+d'(?=\w)", " billions de "),
    (r"(?<=\ben\s)K(?=\s?€)", " tsd "),
    # "€/migliaia" is how Italian headers put it.
    (r"(€|\beuro)\s*/\s*(?=(?:migliaia|milioni|miliardi)\b)", r"\1 "),
)
_CURRENCIES = _rules(
    (r"\b(?:d')?euro(?:s|a|n|t|ja|ina|issa|'s)?\b", " EUR "),
    (r"\bz[łl]ot(?:y|e|ych|ego)\b|(?<!\w)zł\b\.?", " PLN "),
    (r"\bnorske\s+kroner\b", " NOK "),
    (r"\bdanske\s+kroner\b", " DKK "),
    (r"\b(?:svenska\s+)?kronor\b", " SEK "),
    (r"\bdollars?\s+am[ée]ricains?\b|\bd[óo]lares\s+(?:estadounidenses|(?:norte-?)?americanos)\b"
     r"|\bdollari\s+(?:statunitensi|americani)\b|\bUS-Dollar\b|\bamerikanske\s+dollar\b"
     r"|\bdolar[óo]w\s+ameryka[ńn]skich\b", " USD "),
    (r"\bd[óo]lares\b|\bdollari\b|\bdolar[óo]w\b", " dollars "),
    (r"\bfrancs\s+suisses\b|\bfranchi\s+svizzeri\b|\bfrancos\s+suizos\b|\bschweizer\s+franken\b",
     " CHF "),
    (r"\blivres\s+sterling\b|\bsterline\b|\blibras\s+esterlinas\b", " GBP "),
)

_SCALES = _rules(
    # Two words for one scale come first: "miles de millones" is 10^9 and not 10^3.
    (r"\bmil(?:es\s+de)?\s+millones(?:\s+de\b)?|\bmil(?:hares\s+de)?\s+milh[õo]es(?:\s+de\b)?",
     " mrd "),
    # Thousands
    (r"\b(?:milliers|milhares|migliaia)\b(?:\s+d(?:e|i)\b|\s+d')?", " tsd "),
    (r"\bmiles\s+de\b|(?<=\ben\s)miles\b|\bmiles(?=\s+(?:€|euros?\b|EUR\b))", " tsd "),
    (r"\bR\$\s?mil\b(?!\s+milh)|\bmil\s+(?:reais\b|R\$)|\bBRL\s+mil\b", " BRL tsd "),
    (r"\btys\b\.?|\btysi[ąaęe]c\w*", " tsd "),
    (r"\b(?:tusen(?:tals?)?|tusinde?r?|duizend(?:en|tallen)?|tausende?n?)\b", " tsd "),
    (r"\btuha(?:tta|nsia|nsina|nsissa)\b", " tsd "),
    (r"\b(?:tkr|kkr)\b\.?", " tsd kr "),
    (r"(?<!')\bt\.?\s?(?=(?:SEK|NOK|DKK|kr)\b)|(?<!')\bt\.?(?=€|(?:EUR|CHF)\b)", " tsd "),
    # DKKt: Nordic reports never give trillions.
    (r"\b(SEK|NOK|DKK)\s?t\b\.?", r" \1 tsd "),
    # Millions
    (r"\b(?:milion[ie]|millones|millón|milh[õo]es|milh[ãa]o)\b(?:\s+d[ei]\b)?", " mio "),
    (r"\bmilion(?:y|[óo]w|ach|a)\b", " mio "),
    (r"\b(?:miljoner|miljon|millioner|miljoen(?:en)?|miljoon(?:aa|ina|issa|at)|milj)\b\.?",
     " mio "),
    (r"\b(?:mkr|mnkr)\b\.?", " mio kr "),
    (rf"\bmill\b\.?\s?(?={_BESIDE})", " mio "),
    (rf"({_BESIDE}{_NUMBER})\s?mill\b\.?", r"\1 mio "),
    # Thousand millions
    (r"\b(?:miliard[io]|bilh[õo]es|bilh[ãa]o)\b(?:\s+d[ei]\b)?", " mrd "),
    (r"\b(?:miliard(?:y|[óo]w|ach|a)|miljard(?:er|en|ia|eina|eissa)?|milliarder)\b", " mrd "),
    (r"\bmdr?\s?kr\b\.?", " mrd kr "),
    (r"\b(?:mds?|mrds?)\b\.?\s?(?=€|EUR\b)", " mrd "),
    (rf"\bmia\b\.?\s?(?={_BESIDE})", " mrd "),
    (rf"({_BESIDE}{_NUMBER})\s?mia\b\.?", r"\1 mrd "),
)

#: Only in a header: in a cell, 1.000 is a number.
_HEADER = _rules(
    # "€/000" is thousands of euros. "$/000 litres" is a rate.
    (rf"({_MONEY})\s?/\s?'?(?:000|1[.\s]?000){_END}", r"\1 '000"),
    # "x € 1.000", "i 1 000 NOK", "in € 1 mln".
    (rf"(?:\bx|×)\s?({_MONEY})\s?1\s+(?=(?:tsd|mio|mrd|mln)\b)", r"\1 "),
    (rf"(?:\bx|×)\s?({_MONEY})?\s?1[.\s]?000(?![0-9.,]|\s[0-9])", r" \1 x1000 "),
    (rf"\b(?:in|i|en|em|w)\s+({_MONEY})?\s?1[.\s]000\s?({_MONEY})?{_END}", r" \1 x1000 \2 "),
    # What is left may be the unit or an amount: header.py asks.
    (r"(?<![0-9.,])(?<![0-9]\s)1[.\s]000(?![0-9.,]|\s[0-9])", "1000"),
    # What the unit does not hold for.
    (r"\bsauf\s+(?:indication|mention|si\b)|\bsalvo\s+(?:indica|diversa|dove|ove|se\b|que\b|quando)"
     r"|\b(?:se|ove|dove)\s+non\s+(?:altrimenti|diversamente)\b|\bo\s+ile\s+nie\b|\bchyba\s+[żz]e\b"
     r"|\b(?:sofern|soweit|wenn)\s+nicht\b|\bom\s+(?:inte|ej)\s+annat\b"
     r"|\bd[äa]r\s+(?:inte|inget|ej)\s+annat\b"
     r"|\b(?:hvis|om|dersom)\s+ikke\s+an(?:net|det)\b|\bmed\s?mindre\s+an(?:net|det)\b"
     r"|\btenzij\b|\bellei\s+toisin\b", " unless "),
    (r"\bsauf\b|\bhors\b|\bexcept[ée]\b|\b[àa]\s+l'exception\s+d(?:e|es|u)\b"
     r"|\b(?:salvo|eccetto|tranne|excepto|exceto)\b|\bad\s+eccezione\s+d\w+"
     r"|\bcon\s+excepci[óo]n\s+de\b|\bcom\s+exce[çc][ãa]o\s+d\w+"
     r"|\bz\s+wyj[ąa]tkiem\b|\bopr[óo]cz\b|\bau(?:ß|ss)er\b|\bausgenommen\b|\bmit\s+ausnahme\b"
     r"|\b(?:utom|f[öo]rutom|unntatt|undtagen|behalve|uitgezonderd|paitsi)\b"
     r"|\bmed\s+(?:undantag|unntak|undtagelse)\s+(?:av|f[öo]r|af)\b|\bbortset\s+fra\b"
     r"|\bmet\s+uitzondering\s+van\b", " except "),
)

_ROWS = _rules(
    (r"\bpar\s+actions?\b|\bper\s+azion[ei]\b|\bpor\s+acci[óo]n\b|\bpor\s+a[çc]{1,2}[ãa]o\b"
     r"|\bna\s+(?:(?:1|jedn[ąa])\s+)?akcj[ęea]\b|\b(?:per|pr\.?|je|pro)\s+(?:a?ktie|aksje)n?\b"
     r"|\bper\s+(?:gewoon\s+)?aandeel\b|\bosaketta\s+kohti\b|\bosakekohtai\w+"
     r"|/\s?(?:osake|aktie|aksje|action|azione|acci[óo]n|a[çc]{1,2}[ãa]o|akcj[ęea]|aandeel)\b",
     " per share "),
    (r"\bnombre\s+(?:\w+\s+){0,2}d(?:e|es)?\b'?|\bn[úu]mero\s+(?:\w+\s+){0,2}d\w+\b"
     r"|\bliczb\w+|\bantall?(?:et)?\b|\banzahl\b|\baantal\b|\blukum[äa][äa]r[äa]\b"
     r"|\bosakkeiden\s+\w*m[äa][äa]r[äa]\w*", " number of "),
    (r"\bnumber\s+of\s+(?:\w+\s+){0,3}?(?:actions?|azioni|acciones|a[çc]{1,2}[õo]es|akcji|aktier|aksjer"
     r"|aktien|aandelen)\b", " number of shares "),
    # Named for a rate, or for people: what follows in the name does not change that.
    (r"^\W*(?:taux|tasso|tasa|taxa\s+d[eo]|stopa|zinssatz|steuersatz|skattesats|rentesats"
     r"|korkoprosentti)\b.*", "percentage"),
    (r"^\W*(?:effectifs?|dipendenti|empleados|empregados|colaboradores|zatrudnienie|anst[äa]llda"
     r"|ansatte|medarbejdere|mitarbeiter|medewerkers|werknemers)\b"
     r"(?:\s+(?:moyen|medio|m[ée]dio|total[ei]?|tot))?\W*$", "employees"),
)
#: "Résultat dilué" stands under the heading "Résultat par action", like "Diluted" in English.
_DILUTED = re.compile(
    r"^\W*(?:(?:r[ée]sultat\s+)?de\s+base|podstawow[yae]|zwyk[łl][yae])\W*$"
    r"|\bdilu[ée]e?s?\b|\bdilui?t[oaie]\b|\bdilu[íi]d[oa]s?\b|\brozwodnion\w+"
    r"|\b(?:un)?verw[äa]ssert\w*|\bverwaterd\w*|\butsp[äa]dning\b|\b(?:udvandet|utvannet)\b"
    r"|\blaimen(?:nettu|tamaton|nusvaikutu)\w*",
    re.IGNORECASE,
)
_WORD = re.compile(r"[^\W\d_]+")
#: What most cells are made of. A cell with no other word needs none of the rules, which take time.
_PLAIN = frozenset({
    "k", "m", "mm", "mn", "b", "bn", "tn", "l", "cr", "crs", "crore", "crores", "lakh", "lakhs",
    "lac", "lacs", "thousand", "thousands", "million", "millions", "billion", "billions",
    "trillion", "trillions", "mio", "mln", "mrd", "tsd", "rs", "usd", "us", "eur", "gbp", "inr",
    "jpy", "chf", "aud", "cad", "sgd", "approx", "approximately", "about", "around", "net",
    "gross", "to", "per", "cent", "bps", "percent", "nil", "na", "n", "a",
})


def _apply(rules: _Rules, text: str) -> str:
    for pattern, new in rules:
        text = pattern.sub(new, text)
    return text


@lru_cache(maxsize=4096)
def unit_in_english(text: str, header: bool = True) -> str:
    """``text``, which ``tidy`` has been through, with units of other languages put into English."""
    if not header and _PLAIN.issuperset(_WORD.findall(text.lower())):
        return text
    new = _apply(_SCALES, _apply(_CURRENCIES, _apply(_FIRST, text)))
    return _apply(_HEADER, new) if header else new


@lru_cache(maxsize=4096)
def row_in_english(label: str) -> str:
    """A row's name with the words that say it is no amount of money put into English."""
    new = _apply(_ROWS, label)
    if _DILUTED.search(new) and "per share" not in new and "number of" not in new:
        return "diluted"
    return new
