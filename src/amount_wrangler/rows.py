"""Whether a table header's scale reaches one row, judged from the row's name."""

from __future__ import annotations

import re
from functools import lru_cache

from .languages import row_in_english, unit_in_english
from .types import AmbiguousAmount, Scale
from .vocab import tidy

__all__ = ["ASSUMED_MONEY", "covers", "names_money", "not_money", "only_taxes", "row_scale"]

#: The note on a row that no word below places.
ASSUMED_MONEY = "was taken to be an amount of money, as its header says"

_PER_SHARE = re.compile(
    r"/\s?share\b|\bper[\s-]+(?:[\w.]+[\s-]+){0,3}?(?:shares?|units?|ads|adrs?)\b"
    r"|\b(?:EPS|DPS|EPU)\b",
    re.IGNORECASE,
)
#: The rows under an "Earnings per share" heading: the heading is what says so, not the label.
_UNDER_HEADING = re.compile(
    r"\W*(?:basic|diluted)(?:\W+(?:and|&)?\W*diluted)?\W*"
    # "Diluted earnings", "Basic income/(loss)": not "Basic materials", nor a number of shares.
    r"(?:(?:net|earnings|income|loss|profit|and|from|continuing|discontinued|operations|total)\W*)*",
    re.IGNORECASE,
)
#: What a row's name says about its item, and not about the figure: "Common stock, $0.01 par
#: value; 5,000 shares authorized" is money, and so is "Dividends ($1.50 per share)".
_ABOUT = re.compile(
    r"\s*\([^()]*[0-9][^()]*\b(?:par|shares?)\b[^()]*(?:\)|$)"
    r"|\s*\([^()]*\b(?:par|shares?)\b[^()]*[0-9][^()]*(?:\)|$)"
    r"|[\s,]*(?:\b(?:at|of)\s+)?\(?[$€£₹]\s?[0-9][0-9.,]*\)?\s*/?\s*per\s+(?:\w+\s+){0,3}shares?\b"
    r"|\s*\bin\s+excess\s+of\s+(?:par|stated)(?:\s+value)?\b",
    re.IGNORECASE,
)
_STOCK = re.compile(
    r"(?P<item>.*?\b(?:stock|capital|surplus|(?:common|ordinary|preferred|preference|equity)\s+shares)"
    r"\b[^,:;(]*?)(?:[,:;(]|\s-|-\s)[\s-]*"
    r"(?=.*(?:[$€£₹]\s?[0-9.]|\bpar\b|[0-9]\s+(?:\w+\s+){0,3}shares?\b))"
    r"(?=.*(?:\bpar\b|[0-9]\s+(?:\w+\s+){0,3}shares?\b|\bauthori[sz]ed\b.*[0-9]{3})).*",
    re.IGNORECASE,
)
#: "Shares authorized: 3,500,000,000; shares issued: 2,038,893,979" is the row of the stock itself.
_COUNTS_GIVEN = re.compile(r"\W*shares\b[^:]{0,20}:.*[0-9]{1,3}(?:,[0-9]{3}){2}.*", re.IGNORECASE)
#: "Net loss for basic and diluted loss per share" is the whole loss, "Shares used to compute
#: earnings per share" a number of shares.
_USED_FOR = re.compile(
    r"\s+(?:used\b|for\s+(?:the\s+)?(?:basic|diluted|comput|calculat|purpose|per[\s-]))"
    r".*\b(?:per[\s-]+(?:\w+\s+){0,2}shares?|EPS)\b.*",
    re.IGNORECASE,
)
#: A mark for a footnote: "Discount rate (2)", "Earnings per share1". "(x)" is "times".
_FOOTNOTE = re.compile(r"(?:\s*\((?!x\))[a-z0-9]{1,2}\))+$|(?<=[a-z])[0-9¹²³]{1,2}$", re.IGNORECASE)
#: A scale of the row's own: "Risk-weighted assets (in billions)".
_OWN_SCALE = re.compile(
    r"[(\[]([^()\[\]]*(?:\bin\b|000|\b(?:thousand|million|billion|lakh|crore)s?\b|\b(?:tsd|mio|mrd)\b)[^()\[\]]*)[)\]]"
    r"|\b(in\s+(?:thousands|millions|billions|lakhs|crores?))\W*$",
    re.IGNORECASE,
)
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
    # Not "5.875% notes due 2026" or "Impact of a 10% change".
    r"\bratios?\b|\bpercentages?\b|(?<![0-9])(?<![0-9]\s)%|^\W*[0-9.,\s-]+%\W*$|\b(?:number|no\.|nos\.)\s+of\b"
    r"|(?<!at )\b(?:face|par|nominal)\s+value\b"
    r"|\bgrowth\W*$|\bgrowth\s+(?:rate|yoy|y-o-y|\()"
    r"|\b(?:operating|profit|ebitda?|ebit|net|interest|pat|pbt)\s+margins?\b"
    r"|\bpay-?\s?out\W*$|(?<!insurance )\bcover\W*$|\bgearing\b|\badequacy\b|\bturns\W*$"
    r"|\b(?:interest|credit)\s+spreads?\b"
    r"|\bcost\s+of\s+(?:capital|equity|debt)\W*$"
    r"|\b(?:share|strike|exercise)\s+price\W*$|\bas\s+a\s+(?:share|proportion|multiple)\s+of\b"
    r"|\b(?:efficiency|productivity|density|payback)\W*$|\bdays\s+on\s+hand\b"
    r"|(?:\bx|×|\btimes)\s+ebitda\b"
    r"|\baverage\b.*\b(?:life|maturity|tenor|tenure|age|duration)\b|\((?:years|months)\)"
    r"|\byields?\W*$|\b(?:roe|roce|roi|roa|roic|ronw|irr|cagr|crar|nim)\b"
    # The return on a pension's plan assets is an amount.
    r"|(?<!expected )\breturn\s+on\s+(?!(?:the\s+)?(?:plans?\b|schemes?\b))"
    r"|\brates?\s+of\s+(?:return|interest|inflation|(?:\w+\s+)?increases?)\b|^\W*prices?\W*$"
    r"|\b(?:inventory|stock|debtors?|receivables?|creditors?|payables?|assets?|capital)"
    r"\s+turnover\b"
    # "Revenue per user", not "as per the balance sheet".
    r"|(?<!as )\bper\s+(?:user|customer|subscriber|member|employee|fte|head|capita|store|room"
    r"|day|month|sq|square|tonne|ton|kg|mt|barrel)\b|\bscore\W*$"
    # "Interest rates" may be a kind of contract, and "Income taxed at another rate" is income.
    r"|^(?!.*\b(?:at|effects?|impact|subject|different)\b).*\brate\W*$"
    r"|\b(?:rating|leverage|coverage|multiple|multiplier|(?:capacity|asset)\s+utili[sz]ation|attrition|churn)\W*$"
    r"|\bmarket\s+share\b|\bp/e\b|\bev\s?/|\bin\s+times\b|\((?:x|times|bps|days)\)|\bbps\W*$"
    # "Debtor days" and "Days payable", not "due within 90 days".
    r"|^\W*days\b|(?<![0-9])(?<![0-9]\s)\bdays\W*$|\bconversion\s+cycle\b",
    re.IGNORECASE,
)
#: One figure that a ratio is made of, with what may stand before it: "adjusted EBITDA".
_FIGURE = (
    r"(?:(?:net|total|gross|average|avg\.?|adj\.?|adjusted|operating|current|fixed|working|tangible"
    r"|risk[\s-]weighted|shareholders?'?|free|trade|interest|book|bad|long[\s-]term|short[\s-]term"
    r"|other)\s+)*"
    r"(?P<{0}>debts?|borrowings?|loans?|advances|credit|deposits?|equity|capital(?:\s+employed)?"
    r"|(?:net\s+)?worth|assets?|liabilit(?:y|ies)|sales|revenues?|turnover|income|earnings"
    r"|profits?|ebitda?r?|ebit|pat|pbt|cfo|ffo|fcf|cash(?:\s+flows?)?|costs?|expenses?|expenditure|opex|capex"
    r"|depreciation|interest|price|book|value|ev|gdp|receivables|payables|inventor(?:y|ies)"
    r"|provisions?|npas?|npls?|capitali[sz]ation|bill)"
)
#: What stands between the two figures of a ratio.
_OVER = r"\s*(?:/|:|÷|\bover\b|\bto\b|\bvs\.?|\bversus\b|\bdivided\s+by\b)\s*"
_END = r"(?:\s+before\s+(?:interest|tax)\b.*)?\W*(?:\([^)]*\)\W*)?"
_RATIO = re.compile(
    r"\W*" + _FIGURE.format("above") + _OVER + _FIGURE.format("below") + _END,
    re.IGNORECASE,
)
#: "Capex to sales" and "Market cap to sales": whatever comes before "to", unless it moves there.
_TO_FIGURE = re.compile(
    r"(?P<above>.*\w.*)\bto\s+" + _FIGURE.format("below") + _END, re.IGNORECASE
)
#: "Tax/PBT": the first is not one of the figures, so it may be another name of the row.
_SPLIT = re.compile(
    r".*\w" + _OVER.replace("|:", "") + _FIGURE.format("below") + _END, re.IGNORECASE
)
_MOVES = re.compile(
    r"\b(?:trans?fer|re-?class|adjust|reconcil|attribut|relat|pa(?:y|id)|due|add|charge|credited"
    r"|debited|allocat|appropriat|contribut|carried|taken|recogni|conver|writ|movement|exposure"
    r"|distribut|return|capitali[sz]ed|mov|revers|given|made|brought|apportion|assign|subject"
    r"|equal|amorti|accret|accru|up|prior|respect|access|right|loss(?:es)?\s+due)",
    re.IGNORECASE,
)
_PAIR = re.compile(
    r"\W*(?:debt[\s-]+equity|loan[\s-]+deposit|credit[\s-]+deposit|cost-income|price-earnings"
    r"|price-(?:to-)?book)\W*",
    re.IGNORECASE,
)
#: Figures that are written beside each other as two names of one row: "Revenue / income".
_ALIKE = (
    {"sales", "revenue", "turnover", "income", "earning", "profit", "interest"},
    {"debt", "borrowing", "loan", "advance", "credit", "deposit"},
    {"equity", "capital", "worth"},
    {"asset", "liabilitie", "liability"},
    {"cost", "expense", "expenditure"},
    {"receivable", "payable", "advance"},
)
#: What a ratio is not usually measured against, so "Income/expenses" is two sides of one row.
_NOT_BELOW = {"cost", "expense", "expenditure", "liability", "liabilitie", "payable", "provision"}
#: Rows with a word for money that may still be a rate, a price or a share.
_DOUBTFUL = re.compile(
    r"\bmargins?\b(?!\s+(?:money|deposits?|with|accounts?|calls?|loans?))|\bspreads?\W*$"
    r"|\bcost\s+of\s+(?:funds|borrowings?|deposits)\W*$|\bcover\W*$|\bnp[al]s?\b"
    r"|\b(?:change|increase|decrease|variance|conversion|yoy|y-o-y|qoq)\W*$"
    r"|\b(?:yoy|qoq|vs|versus|average|profitability)\b|\beffective\s+interest\W*$"
    r"|\breturn\s+on\b|\brates?\W*$|\b(?:occupancy|utili[sz]ation)\W*$|\bper\s?cent\b"
    r"|^\W*(?:balance\s+)?(?:outstanding(?=\W*$|\W+(?:at|as|on|beginning|end)\b)"
    r"|granted|vested|(?:un|non-?)vested|exercis|forfeited|cancel)"
    r"|\b(?:mix|burden|incidence|intensity|penetration)\W*$"
    r"|\b(?:revenue|sales|segment|profit)\s+share\W*$"
    r"|\b(?:unit|market|selling|issue|share|strike|exercise)\b.*\bprices?\b"
    # "Revenue per passenger", not "as per the books".
    r"|(?<!as )\bper\s+(?!the\b|last\b|our\b|books?\b|notes?\b|schedule|annexure|audited"
    r"|accounts?\b"
    r"|statement|balance|financial|ind\b|ifrs|gaap|law\b|annum\b)[a-z]",
    re.IGNORECASE,
)
#: Rows named for something that is counted and nothing else: "Employees", "Total customers". With
#: more in the name it may be money: "Staff welfare", "Advances from customers".
_COUNTED = re.compile(
    r"\W*(?:(?:total|average|active|new|permanent|contract|temporary|registered|paying|unique|full"
    r"|part|time|our|sales|production)[\s-]+)*"
    r"(?:head\s?counts?|employees|staff|workforce|workers|ftes?|people|customers|clients|users"
    r"|subscribers|members|patients|students|visitors|passengers|shops|branches|outlets|countries"
    r"|rooms|beds|orders|shipments|visits|downloads|volumes?|quantity|quantities|units|tonnes|tons"
    r"|tonnage|barrels|litres|liters|kg|mw|mwh|gwh|kwh|acres|hectares)"
    r"(?:\s+(?:sold|served|added|produced|shipped|(?:as\s+)?at\b.*|\(.*))?\W*",
    re.IGNORECASE,
)
#: Words of rows that are money, or that sum up or split a statement of it. A row with none of
#: them is scaled with a note.
_MONEY = re.compile(
    r"\b(?:accounts?|accru\w*|accumulated|acqui\w*|addition\w*|adjust\w*|advances?"
    r"|allowances?|amorti[sz]\w*|amounts?|appropriat\w*|assets?|associates?|balances?|banks?|benefits?"
    r"|bills?|block|bonds?|bonus\w*|borrow\w*|budget|building\w*|businesse?s?|capex|capital\w*|cash"
    r"|cfo|charge[sd]?|claims?|closing|collect\w*|commissions?|commitments?|compensation"
    r"|comprehensive|consideration|consum\w*|conting\w*|contributions?|conversion|costs?|credit\w*"
    r"|currency|current|debentures?|debit\w*|debts?|debtors?|deduct\w*|deferred|deficit|delet\w*"
    r"|depletion|deposits?|depreciat\w*|derivatives?|discount\w*|disburs\w*|disposals?|dispose\w*"
    r"|disputed|dividends?|donations?|due|dues|dut(?:y|ies)|earnings|ebit|ebitda?|elimination\w*|equity"
    r"|equipment|exceptional|exchange|expen[ds]\w*|expenses?|fees?|financ\w*|fixtures|funds?|funding"
    r"|furniture|gains?|goods|goodwill|grants?|gross|gst|guarantees?|hedg\w*|impair\w*|income"
    r"|inflows?|instruments?|insurance|intangibles?|interests?|inventor\w*|invest\w*"
    r"|joint ventures?|land|lease\w*|lend\w*|lev(?:y|ies)|liabilit\w*|liquid\w*|loans?"
    r"|loss|losses|machinery"
    r"|materials?|money|mortgages?|net|non.current|obligations?|opening|other|others|outflows?|outstanding"
    r"|overdrafts?|overheads?|owners|paid|pat|pay\w*|pbt|pensions?|plant|premiums?|prepa\w+|prices?"
    r"|proceeds|products?|profits?|property|provi\w+|purchas\w*|rates and taxes|real estate"
    r"|receipts?|receiv\w*|reclass\w*|recogni[sz]\w*|refunds?|re-?measure\w*|remuneration|rent\w*"
    r"|repa\w+"
    r"|reserves?|revaluation|revenues?|right.of.use|royalt\w*|salar(?:y|ies)|sales?|savings|secur\w*"
    r"|segments?|services|settle\w*|spares|spend\w*|sub-?total|stocks?|subsid\w*|surplus|swaps?"
    r"|tax|taxes|taxation|tds|total|trade|transactions?|transfer\w*|translation|turnover|unallocated"
    r"|unsecured|value|vat|vehicles|wages|warrants?|welfare|work.in.progress|worth|write|written)\b",
    re.IGNORECASE,
)
_TAXES = re.compile(
    r"\b(?:gst|vat|hst|pst|tds|tax(?:es)?|cess|dut(?:y|ies)|lev(?:y|ies)|excise)\b", re.IGNORECASE
)
#: What a header leaves out because it is not money. Anything else it names, as in "excluding GST"
#: or "excluding discontinued operations", may just say how the figures were worked out.
_LEFT_OUT = re.compile(
    r"\bper\b|\bshares?\b|\b(?:eps|dps|epu|kpis?|statistics|statistical|metrics|tonn?e?s?)\b"
    r"|\boperational\b|\boperating data\b",
    re.IGNORECASE,
)
_SHARES_SCALED = re.compile(r"\bshares\b.*\bin\s+(?:thousands|millions|billions)", re.IGNORECASE)
_FILLER = {"data", "amount", "information", "figure", "and", "the", "for", "or"}


def covers(scale: Scale, label: str) -> tuple[bool, bool]:
    """Whether the header's scale applies to the row ``label``, and whether its currency does."""
    label = _item(label)
    left_out = " ".join(row_in_english(part) for part in scale.exceptions)
    per_share = bool(_PER_SHARE.search(label))
    if scale.multiplier > 1 and label and _UNDER_HEADING.fullmatch(label):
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
        if _SHARES_SCALED.search(left_out):
            raise AmbiguousAmount(
                f"{label!r} may be a number of shares, which have a scale of their own in the "
                f"header {scale.text!r}"
            )
        if _SHARE_COUNT.search(label):
            return False, False
        raise AmbiguousAmount(
            f"{label!r} may be a number of shares, which the header {scale.text!r} leaves out"
        )
    words = _stems(label)
    for phrase in re.split(r",|&|\band\b", _PER_SHARE.sub(" ", left_out).lower()):
        needed = _stems(phrase) - _FILLER - {"share"}
        if needed and needed <= words:
            if _LEFT_OUT.search(phrase) or _NOT_MONEY.search(phrase) or _COUNTED.fullmatch(phrase):
                return False, False
            raise AmbiguousAmount(
                f"the header {scale.text!r} leaves out {phrase.strip()!r}: {label!r} may be such a "
                "row, or the header may only say how its figures were worked out"
            )
    return _money_row(scale, label)


def _money_row(scale: Scale, label: str) -> tuple[bool, bool]:
    if scale.multiplier > 1 and _other_kind(label):
        raise AmbiguousAmount(
            f"{label!r} is not an amount of money, or is one of a single share: the scale in "
            f"{scale.text!r} may not reach it"
        )
    return True, True


def _other_kind(label: str) -> bool:
    return bool(_NOT_MONEY.search(label) or _COUNTED.fullmatch(label) or _ratio(label))


def not_money(name: str) -> bool:
    """Whether a row or column is named for a ratio, a rate, a count or a figure per share."""
    name = _item(name)
    return _other_kind(name) or bool(_PER_SHARE.search(name))


def row_scale(label: str) -> str | None:
    """The part of a row's name that may state a scale of its own, as in "Assets (in billions)"."""
    found = _OWN_SCALE.search(unit_in_english(tidy(label)))
    return (found[1] or found[2]) if found else None


@lru_cache(maxsize=1024)
def _item(label: str) -> str:
    """The row's name without footnote marks and without what only describes the item."""
    label = _FOOTNOTE.sub("", row_in_english(tidy(label)))
    label = _USED_FOR.sub("", _ABOUT.sub(" ", label)).strip()
    if _COUNTS_GIVEN.fullmatch(label):
        return "stock"
    stock = _STOCK.fullmatch(label)
    if stock and not _SHARE_COUNT.search(stock["item"]):
        # "Common shares, $0.20 par value" is what they were paid in at, not how many there are.
        label = re.sub(r"\bshares\b", "stock", stock["item"], flags=re.IGNORECASE)
    return label.strip()


@lru_cache(maxsize=1024)
def _ratio(label: str) -> bool:
    """Whether the row is one figure measured against another: "Debt/Equity", "Capex to sales"."""
    label = re.sub(r"-to-", " to ", label, flags=re.IGNORECASE)
    if _PAIR.fullmatch(label):
        return True
    found = _TO_FIGURE.fullmatch(label)
    if found:
        return not _MOVES.search(found["above"])
    found = _RATIO.fullmatch(label)
    if not found:
        return False
    above, below = (found[end].lower().split()[-1].rstrip("s") for end in ("above", "below"))
    return below not in _NOT_BELOW and not any({above, below} <= alike for alike in _ALIKE)


@lru_cache(maxsize=1024)
def names_money(label: str) -> bool:
    """Whether the row's name says that it holds an amount of money, and nothing in it doubts it."""
    label = _item(label)
    return bool(_MONEY.search(label)) and not (
        _DOUBTFUL.search(label) or _RATIO.fullmatch(label)
        or (_SPLIT.fullmatch(label) and not _MOVES.search(label))
    )


def only_taxes(exceptions: tuple[str, ...]) -> bool:
    """Whether the exceptions are taxes, as in "excluding GST": that describes every row."""
    return all(
        _TAXES.search(e) and not _LEFT_OUT.search(e) and not _NOT_MONEY.search(e)
        for e in exceptions
    )


def _stems(text: str) -> set[str]:
    """The words, with a plural "s" off, so "ratios" covers "Current ratio"."""
    return {w[:-1] if len(w) > 3 and w.endswith("s") else w
            for w in re.findall(r"[a-z]+", text.lower())}
