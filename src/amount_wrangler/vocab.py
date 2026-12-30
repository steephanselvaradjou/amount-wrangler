"""The words: scales, currencies, and what each is called."""

from __future__ import annotations

import re

#: Scale words that mean one thing whatever their case, as powers of ten.
SCALE_WORDS: dict[str, int] = {
    "thousand": 3, "thousands": 3, "k": 3,
    "lakh": 5, "lakhs": 5, "lac": 5, "lacs": 5,
    "thous": 3, "thsd": 3, "tsd": 3, "tausend": 3,
    "million": 6, "millions": 6, "mn": 6, "mln": 6, "mio": 6, "millionen": 6,
    "crore": 7, "crores": 7, "cr": 7, "crs": 7,
    "billion": 9, "billions": 9, "bn": 9,
    "mrd": 9, "mld": 9, "mlrd": 9, "milliard": 9, "milliards": 9, "milliarde": 9,
    "milliarden": 9,
    "trillion": 12, "trillions": 12, "tn": 12, "trn": 12,
}
#: Scale words of languages that write 1.234,5: next to one, "1.234" is not clearly 1.234.
CONTINENTAL = frozenset({
    "tsd", "tausend", "mio", "millionen", "mrd", "mld", "mlrd", "milliard", "milliards",
    "milliarde", "milliarden",
})
#: Short forms that differ by language: "mil" is a million in English and a thousand in Portuguese.
UNSURE = frozenset({
    "mil", "mill", "mills", "mille", "mia", "md", "mds", "bil", "bill", "tril", "thou", "ths",
    "arab", "kharab", "hazar", "oku", "man",
})
#: Scales that languages.py does not read. A header with one must not count as having none.
FOREIGN = re.compile(
    # 10^12 in most of Europe, and 10^9 to many who write in Spanish.
    r"\b(?:billions?\s+de|en\s+billions?|bill[oó]n|billones|bili[aã]o|bili[oõ]es|biljoen|biljoner"
    r"|biljon|billioner|bilion\w*|bilioni"
    # Two scales in a row, and "hundreds of thousands".
    r"|(?:tsd|mio|mrd|centaines?|cent|dix|dizaines|centinaia|decine|cientos|cien|decenas|centenas|cem"
    r"|dezenas|setk[ia]\w*|dziesi[ąa]t\w+|hundra|hundre|tio|zehn|hundert|honderd|tien|satoja"
    r"|kymmeni[äa])\s+(?:d[ei]\s+)?(?:tsd|mio|mrd)"
    # Czech, Slovak, Hungarian, Romanian, Croatian, Slovene, Baltic and Turkish
    r"|tis|tis[ií]c\w*|ezer|milli[oó]|milli[aá]|mili[oó]n\w*|mii\s+(?:de\s+)?(?:lei|ron|eur\w*)|milioane"
    r"|miliarde|milijun\w*|milijon\w*|tisu[cć]\w*|tiso[cč]\w*|t[uū]kst\w*|milyon|milyar"
    r"|bin\s+(?:tl|try)|\w+tausend|(?:honderd|tien)duizend\w*|(?:hundra|hundre|tio|ti)tusen\w*|ktkr|mila\s+euro"
    # Russian, Ukrainian, Bulgarian and Greek
    r"|тыс\w*|тис|хил|млн|млрд|миллион\w*|миллиард\w*|χιλ\w*|εκατ\w*|δισ\w*)\b"
    # Chinese, Japanese and Korean
    r"|[十百千万萬億亿兆]+\s*(?:円|元|日元|美元|港元|韩元|ドル|$|[)）])|[천만억]\s*원",
    re.IGNORECASE,
)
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
KRONER = ("SEK", "NOK", "DKK", "ISK")

SYMBOLS: dict[str, tuple[str, ...]] = {
    "₹": ("INR",), "€": ("EUR",), "£": ("GBP",), "$": DOLLARS, "¥": YEN, "₨": RUPEES,
    "US$": ("USD",), "A$": ("AUD",), "AU$": ("AUD",), "C$": ("CAD",), "CA$": ("CAD",),
    "S$": ("SGD",), "SG$": ("SGD",), "HK$": ("HKD",), "NZ$": ("NZD",), "NT$": ("TWD",),
    "MX$": ("MXN",), "R$": ("BRL",), "RM": ("MYR",), "Rp": ("IDR",),
    "KSh": ("KES",), "Ksh": ("KES",), "kr": KRONER, "Kr": KRONER, "zł": ("PLN",), "Kč": ("CZK",),
    "₩": ("KRW",), "₦": ("NGN",), "₱": ("PHP",), "₺": ("TRY",), "฿": ("THB",), "₫": ("VND",),
    "₪": ("ILS",), "₽": ("RUB",), "₴": ("UAH",), "₵": ("GHS",),
}
#: The marks that are not plain words, as a pattern.
MARKS = (
    r"(?:(?<![A-Za-z])(?:(?:US|HK|NZ|NT|MX|CA|AU|SG|A|C|S|R)\$|(?:zł|Kč)(?!\w)"
    r")|[₹$€£¥₨₩₦₱₺฿₫₪₽₴₵])"
)
_COMMON = frozenset({
    "INR", "USD", "EUR", "GBP", "AUD", "CAD", "SGD", "HKD", "NZD", "JPY", "CNY", "CHF",
    "AED", "SAR", "QAR", "KWD", "BHD", "OMR", "PKR", "NPR", "LKR", "BDT", "MUR", "SCR",
    "MYR", "THB", "IDR", "PHP", "VND", "KRW", "TWD", "ZAR", "NGN", "KES", "EGP", "BRL",
    "MXN", "SEK", "NOK", "DKK", "PLN", "CZK", "HUF", "ILS", "RUB",
})
#: The rest of ISO 4217. Many are words or names in lower case ("try", "Ron"), so in a text
#: these count in capitals only.
_RARE = frozenset({
    "AFN", "ALL", "AMD", "AOA", "ARS", "AWG", "AZN", "BAM", "BBD", "BGN", "BIF", "BMD", "BND",
    "BOB", "BSD", "BTN", "BWP", "BYN", "BZD", "CDF", "CLP", "COP", "CRC", "CUP", "CVE", "DJF",
    "DOP", "DZD", "ERN", "ETB", "FJD", "FKP", "GEL", "GHS", "GIP", "GMD", "GNF", "GTQ", "GYD",
    "HNL", "HTG", "IQD", "IRR", "ISK", "JMD", "JOD", "KGS", "KHR", "KMF", "KPW", "KYD", "KZT",
    "LAK", "LBP", "LRD", "LSL", "LYD", "MAD", "MDL", "MGA", "MKD", "MMK", "MNT", "MOP", "MRU",
    "MVR", "MWK", "MZN", "NAD", "NIO", "PAB", "PEN", "PGK", "PYG", "RON", "RSD", "RWF", "SBD",
    "SDG", "SHP", "SLE", "SOS", "SRD", "SSP", "STN", "SVC", "SYP", "SZL", "TJS", "TMT", "TND",
    "TOP", "TRY", "TTD", "TZS", "UAH", "UGX", "UYU", "UZS", "VES", "VUV", "WST", "XAF", "XCD",
    "XCG", "XOF", "XPF", "YER", "ZMW", "ZWG",
})
CODES = _COMMON | _RARE
#: Capitals that mean something else in reports: "ALL AMOUNTS", SSP the fertiliser, SDG the goals.
_ALSO_WORDS = {
    "ALL", "AMD", "BAM", "BIF", "BOB", "CDF", "CUP", "CVE", "ERN", "GIP", "MDL", "NIO", "SBD",
    "SDG", "SLE", "SOS", "SSP", "STN", "TMT", "TOP",
}
CURRENCY_WORDS: dict[str, tuple[str, ...]] = {
    "rs": RUPEES, "rupee": RUPEES, "rupees": RUPEES, "dollar": DOLLARS, "dollars": DOLLARS,
    "euro": ("EUR",), "euros": ("EUR",), "yen": ("JPY",), "rmb": ("CNY",), "yuan": ("CNY",),
    "renminbi": ("CNY",), "ringgit": ("MYR",), "baht": ("THB",), "reais": ("BRL",),
    "naira": ("NGN",), "rupiah": ("IDR",), "zloty": ("PLN",), "rand": ("ZAR",),
    "kroner": ("NOK", "DKK"),
}


def currency_code(code: str) -> str:
    """``code`` in capitals, if ISO 4217 has it."""
    if not isinstance(code, str) or code.upper() not in CODES:
        raise ValueError(f"unknown currency code {code!r}: use an ISO 4217 code such as \"EUR\"")
    return code.upper()


def currency_of(token: str) -> tuple[str, ...]:
    """The currencies a symbol, code or word can stand for; empty if it is none."""
    if token in SYMBOLS:
        return SYMBOLS[token]
    word = token.rstrip(".")
    if word in SYMBOLS:
        return SYMBOLS[word]
    if word.upper() in _COMMON or (word in _RARE and word not in _ALSO_WORDS):
        return (word.upper(),)
    return CURRENCY_WORDS.get(word.lower(), ())


#: "U.S. dollars", "Indian rupees": a country settles which one is meant.
_NAMED = {
    r"(?:US|American) dollars?": "USD", r"Canadian dollars?": "CAD",
    r"Australian dollars?": "AUD", r"Singapore dollars?": "SGD",
    r"Hong Kong dollars?": "HKD", r"New Zealand dollars?": "NZD",
    r"Indian rupees?": "INR", r"Pakistani? rupees?": "PKR",
    r"Nepal(?:ese|i) rupees?": "NPR", r"Sri Lankan? rupees?": "LKR",
    r"pounds? sterling": "GBP", r"(?:New )?Taiwan dollars?": "TWD",
    r"(?:South )?Korean won": "KRW", r"of won": "KRW", r"Swiss francs?": "CHF",
}
_NAMED_PATTERNS = [
    (re.compile(r"\b" + name.replace(" ", r"\s+") + r"\b", re.IGNORECASE), code)
    for name, code in _NAMED.items()
]
#: R is rand before an amount or a scale. "R2" is more likely a row number.
_RAND = re.compile(
    r"(?<![A-Za-z])R(?=\s?'?(?:000|(?:[0-9][0-9.]*\s?)?(?:k|m|mn|bn|million|billion)\b|[0-9]{3}"
    r"|[0-9]{1,3}[\s,.'][0-9]{2}))"
)
#: T€, TEUR and TCHF are thousands in German, not trillions.
_TAUSEND = re.compile(r"(?<![A-Za-z])T\s?(?=€|(?:EUR|CHF|[Ee]uro)\b)")
_NAMED_HINT = re.compile(r"dollar|rupee|sterling|won\b|franc", re.IGNORECASE)

_CODE = "(?:" + "|".join(sorted(_COMMON)) + ")"
_SHORT = r"(?i:mio|mrd|tsd|mill|mln|mn|mia|bn)\b\.?"
_FULL = r"(?i:thousand|million|billion|trillion|crores?|lakhs?|lacs?|cr)\b\.?"
#: A unit before its number: "TEUR 478", "MSEK 5", "Mio. EUR 5", "EURm 5", "US$ million 5".
#: T is thousands only beside the currencies of those who write it so.
UNIT_FIRST = (
    r"(?<![A-Za-z0-9])(?:"
    rf"(?P<glued>[KkMm])\s?(?P<of>{_CODE}(?![A-Za-z])|€)"
    r"|(?P<t>[Tt])\s?(?P<oft>(?:EUR|CHF|SEK|NOK|DKK|[Ee]uro)(?![A-Za-z])|€)"
    r"|(?P<kr>(?:[MmTt]|Mn|mn|Md|md)kr)\b\.?"
    rf"|(?P<short>(?i:mio|mrd|tsd|mln)\b\.?)\s?(?P<ofshort>{_CODE}(?![A-Za-z])|(?i:euro)\b|{MARKS})"
    rf"|(?P<full>{_SHORT}|{_FULL})\s(?P<offull>{_CODE}(?![A-Za-z]))"
    rf"|(?P<cur>{_CODE}|{MARKS}|(?i:rs)\b\.?|(?i:euro)\b)"
    rf"(?:\s?(?P<scale>{_SHORT}|{_FULL})|(?P<letter>bn|[mkKM])(?![A-Za-z]))"
    rf"|(?P<code>{_CODE})\s(?P<capital>[MK])(?![A-Za-z])"
    r")"
)
_UNIT_FIRST = re.compile(
    UNIT_FIRST + r"\s{0,3}(?P<number>[-+(~]?\s?\.?[0-9](?:[0-9.,']|\s(?=[0-9]{3}(?![0-9])))*)"
)
#: "5 MEUR" and "5 MSEK". "5 TEUR" is known to tidy and to the rules for other languages.
_GLUED_AFTER = re.compile(rf"(?<=[0-9])\s?([KkMm])({_CODE})(?![A-Za-z])")
_OTHER_END = re.compile(r"\s*(?:-|to|and)\s*[0-9][0-9.,']*(?=\)?$)")


def unit_after(text: str) -> str:
    """``TEUR 478`` as ``478 Tsd EUR``: a unit before its number goes behind it."""
    if len(text) > 4:
        text = _GLUED_AFTER.sub(
            lambda m: f" {'Mio' if m[1] in 'Mm' else 'Tsd'} {m[2]}", text
        )
    if not re.match(r"[^0-9]*[A-Za-z][^0-9]*[0-9]", text):
        return text
    found = list(_UNIT_FIRST.finditer(text))
    for match in reversed(found):
        g = match.groupdict()
        if g["kr"]:
            unit = g["kr"]
        elif g["glued"]:
            unit = ("Mio " if g["glued"] in "Mm" else "Tsd ") + g["of"]
        elif g["t"]:
            unit = "Tsd " + g["oft"]
        else:
            scale = g["short"] or g["full"] or g["scale"] or g["letter"] or g["capital"]
            unit = f"{scale} {g['ofshort'] or g['offull'] or g['cur'] or g['code']}"
        number = g["number"].rstrip(".,")
        end = match.start("number") + len(number)
        other = _OTHER_END.match(text, end) if len(found) == 1 else None
        if other:  # "TEUR 5-7"
            number, end = number + other.group(), other.end()
        text = f"{text[:match.start()]}{number} {unit}{text[end:]}"
    return text


#: One spelling for characters that differ only in how they were typed.
_SAME = str.maketrans({
    **dict.fromkeys("–—−‐‑", "-"), **dict.fromkeys("’‘ʼ`", "'"),
    **dict.fromkeys("\u200b\u200e\u200f\ufeff\u2060", None),
    "≈": "~", "∼": "~", "＄": "$", "％": "%", "（": "(", "）": ")",
})


def tidy(text: str) -> str:
    """``text`` with dashes, quotes, invisible characters and currency names made uniform."""
    text = text.translate(_SAME)
    if "U." in text:
        text = re.sub(r"\bU\.\s?S\.(?:\s?A\.)?", "US", text)
    if " $" in text:
        text = re.sub(r"\b(US|HK|NZ|NT) \$", r"\1$", text)
    if "T" in text:
        text = _TAUSEND.sub("Tsd ", text)
    if "R" in text:
        text = _RAND.sub("ZAR ", text)
    if _NAMED_HINT.search(text):
        for pattern, code in _NAMED_PATTERNS:
            text = pattern.sub(code, text)
    return text.strip()
