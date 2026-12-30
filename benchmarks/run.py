"""Score amount readers against a case file.

    python benchmarks/run.py                              # every reader that is installed
    python benchmarks/run.py --file heldout.jsonl
    python benchmarks/run.py --misses amount-wrangler
    python benchmarks/run.py --no-south-asian             # leave out lakh, crore and rupees

Three outcomes: ``right``; ``no answer``, where the reader gave none and there was one; and
``wrong``, an answer that is not the right one, which includes any answer to a text that has
none. Readers without a header argument are scored on the cases with no header.
"""

from __future__ import annotations

import argparse
import json
import logging
import re
import sys
from collections.abc import Callable
from decimal import Decimal
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
Reader = Callable[[dict[str, Any]], "dict[str, Any] | None"]


#: Scales, grouping and currency marks used in India and its neighbours.
SOUTH_ASIAN = re.compile(
    r"[₹₨]|\bRs|\bRe\b|INR|PKR|NPR|LKR|rupee|paise|lakh|lac|crore|/-|\bCrs?\b|\d ?crs?\b"
    r"|(?<![A-Za-z])\d[\d.]* ?L\b|\b\d{1,2}(?:,\d\d)+,\d{3}",
    re.I,
)


def load(name: str) -> list[dict[str, Any]]:
    lines = (HERE / name).read_text(encoding="utf-8").splitlines()
    return [json.loads(line) for line in lines if line.strip()]


def amount_wrangler() -> Reader:
    from amount_wrangler import AmountError, parse_amount

    def read(case: dict[str, Any]) -> dict[str, Any] | None:
        try:
            a = parse_amount(
                case["text"], scale=case.get("header"), label=case.get("label"),
                default_currency=case.get("default_currency"),
                decimal_mark=case.get("decimal_mark"),
            )
        except AmountError:
            return None
        return {
            "low": a.low, "high": a.high, "kind": a.kind.value, "currency": a.currency,
            "currency_open": bool(a.currency_options), "approximate": a.approximate,
        }

    return read


def price_parser() -> Reader:
    from price_parser import Price

    def read(case: dict[str, Any]) -> dict[str, Any] | None:
        value = Price.fromstring(case["text"]).amount
        return None if value is None else {"low": value, "high": value}

    return read


def quantulum3() -> Reader:
    from quantulum3 import parser

    logging.disable(logging.CRITICAL)

    def read(case: dict[str, Any]) -> dict[str, Any] | None:
        try:
            found = parser.parse(case["text"])
        except Exception:  # it raises several kinds on odd input
            return None
        if len(found) != 1:
            return None
        value = Decimal(str(found[0].value))
        if found[0].unit.name == "basis point":
            value /= 100
        return {"low": value, "high": value}

    return read


READERS: dict[str, Callable[[], Reader]] = {
    "amount-wrangler": amount_wrangler, "price-parser": price_parser, "quantulum3": quantulum3,
}


def outcome(case: dict[str, Any], answer: dict[str, Any] | None) -> str:
    """Other readers return a value only, so only the value is held against them."""
    want = case["expect"]
    if answer is None:
        return "right" if want is None else "no answer"
    if want is None:
        return "wrong"
    for key, got in answer.items():
        expected = Decimal(want[key]) if key in ("low", "high") else want[key]
        if got != expected:
            return "wrong"
    return "right"


def main() -> int:
    options = argparse.ArgumentParser(description=str(__doc__).splitlines()[0])
    options.add_argument("--file", default="corpus.jsonl")
    options.add_argument("--misses", metavar="READER", choices=READERS)
    options.add_argument("--no-south-asian", action="store_true")
    chosen = options.parse_args()
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    cases = load(chosen.file)
    if chosen.no_south_asian:
        parts = ("text", "header", "default_currency")
        cases = [
            c for c in cases if not SOUTH_ASIAN.search(" ".join(c.get(p) or "" for p in parts))
        ]
    print(f"{'reader':<17}{'cases':>6}{'right':>7}{'no answer':>11}{'wrong':>7}")
    for name, make in READERS.items():
        if chosen.misses not in (None, name):
            continue
        try:
            read = make()
        except ImportError:
            print(f"{name:<17} not installed")
            continue
        mine = [
            c for c in cases
            if name == "amount-wrangler" or not (c.get("header") or c.get("default_currency"))
        ]
        results = [(c, a, outcome(c, a)) for c in mine for a in [read(c)]]
        count = [r for *_, r in results].count
        print(f"{name:<17}{len(mine):>6}{count('right'):>7}{count('no answer'):>11}"
              f"{count('wrong'):>7}")
        if chosen.misses:
            for case, answer, result in results:
                if result != "right":
                    shown = {k: case[k] for k in ("text", "header", "label") if k in case}
                    print(f"  {result}: {case['id']} {shown}\n    want {case['expect']}"
                          f"\n    got  {answer}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
