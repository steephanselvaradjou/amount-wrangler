"""Whether a table header's scale reaches one row, judged from the row's name."""

from __future__ import annotations

import re

from .types import AmbiguousAmount, Scale
from .vocab import tidy

__all__ = ["ASSUMED_MONEY", "covers", "names_money", "only_taxes"]

#: The note on a row that no word below places.
ASSUMED_MONEY = "was taken to be an amount of money, as its header says"

_PER_SHARE = re.compile(
    r"/\s?share\b|\bper[\s-]+(?:[\w.]+[\s-]+){0,3}?(?:shares?|units?|ads|adrs?)\b"
    r"|\b(?:EPS|DPS|EPU)\b",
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
    r"|\b(?:face|par|nominal)\s+value\b"
    r"|\bgrowth\W*$|\bgrowth\s+(?:rate|yoy|y-o-y|\()"
    r"|\b(?:operating|profit|ebitda?|ebit|net|pat|pbt)\s+margins?\b"
    r"|\byields?\W*$|\b(?:roe|roce|roi|roa|roic|ronw|irr|cagr|crar|nim)\b"
    # The return on a pension's plan assets is an amount.
    r"|\breturn\s+on\s+(?!(?:the\s+)?(?:plan\b|scheme\b))"
    r"|\b(?:inventory|stock|debtors?|receivables?|creditors?|payables?|assets?|capital)"
    r"\s+turnover\b"
    # "Revenue per user", not "as per the balance sheet".
    r"|(?<!as )\bper\s+(?:user|customer|subscriber|member|employee|fte|head|capita|store|room"
    r"|day|month|sq|square|tonne|ton|kg|mt|barrel)\b|\bscore\W*$"
    r"|\b(?:rate|leverage|coverage|multiple|occupancy|utili[sz]ation|attrition|churn)\W*$"
    r"|\bmarket\s+share\b|\bp/e\b|\bev\s?/|\bin\s+times\b|\((?:x|times|bps|days)\)|\bbps\W*$"
    # "Debtor days" and "Days payable", not "due within 90 days".
    r"|^\W*days\b|(?<![0-9])(?<![0-9]\s)\bdays\W*$|\bconversion\s+cycle\b",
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
            if _LEFT_OUT.search(phrase) or _NOT_MONEY.search(phrase) or _COUNTED.fullmatch(phrase):
                return False, False
            raise AmbiguousAmount(
                f"the header {scale.text!r} leaves out {phrase.strip()!r}: {label!r} may be such a "
                "row, or the header may only say how its figures were worked out"
            )
    return _money_row(scale, label)


def _money_row(scale: Scale, label: str) -> tuple[bool, bool]:
    if scale.multiplier > 1 and (_NOT_MONEY.search(label) or _COUNTED.fullmatch(label)):
        raise AmbiguousAmount(
            f"{label!r} is not an amount of money, or is one of a single share: the scale in "
            f"{scale.text!r} may not reach it"
        )
    return True, True


def names_money(label: str) -> bool:
    """Whether the row's name says that it holds an amount of money."""
    return bool(_MONEY.search(tidy(label)))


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
