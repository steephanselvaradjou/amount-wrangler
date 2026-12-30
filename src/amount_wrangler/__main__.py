"""``amount-wrangler "$5.2M"``: read amounts from the command line."""

from __future__ import annotations

import argparse
import json
import sys

from . import __version__, tool
from ._api import diagnose
from ._core import currency_code, exponent_of
from ._types import AmountError


def _currency(code: str) -> str:
    try:
        return currency_code(code)
    except ValueError:
        raise argparse.ArgumentTypeError(f"unknown currency code {code!r}") from None


def _scale(name: str) -> str:
    if exponent_of(name) is None:
        raise argparse.ArgumentTypeError(f"unknown scale {name!r}")
    return name


def main(argv: list[str] | None = None) -> int:
    """0 when every amount was read, 1 when any was not, 2 for a wrong option."""
    for stream in (sys.stdout, sys.stderr):
        # Windows consoles default to a code page without some currency signs.
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser(
        prog="amount-wrangler", description="Read written business amounts as exact values.",
        epilog='Put -- before an amount that starts with a dash: amount-wrangler -- "-5 million"',
    )
    parser.add_argument("amount", nargs="+", help='an amount, quoted: "€5.2 million"')
    parser.add_argument("--header", help='the table header above it: "(US$ in millions)"')
    parser.add_argument("--label", help='the row it is in: "Diluted EPS"')
    parser.add_argument("--basis", choices=["gross", "net"])
    parser.add_argument("--currency", type=_currency, help="for a bare number, or for $, ¥ and Rs")
    parser.add_argument("--decimal-mark", choices=[".", ","], help="settles 1.234 and 12,50")
    parser.add_argument("--cr", choices=["crore", "credit"], help="settles 1,234.50 Cr")
    show = parser.add_mutually_exclusive_group()
    show.add_argument("--to", type=_scale, metavar="SCALE", help="print it in million, crore, ...")
    show.add_argument("--json", action="store_true", help="one JSON object a line")
    parser.add_argument("--version", action="version", version=f"%(prog)s {__version__}")
    options = parser.parse_args(argv)

    failed = False
    for text in options.amount:
        found = diagnose(
            text, scale=options.header, label=options.label, basis=options.basis,
            default_currency=options.currency, decimal_mark=options.decimal_mark, cr=options.cr,
        )
        failed = failed or found.amount is None
        if options.json:
            answer = tool.call({
                "text": text, "header": options.header, "label": options.label,
                "basis": options.basis, "default_currency": options.currency,
                "decimal_mark": options.decimal_mark, "cr": options.cr,
            })
            print(json.dumps({"text": text, **answer}, ensure_ascii=False))
        elif options.to and found.amount is not None:
            try:
                print(f"{found.amount.to(options.to):f}")
            except AmountError as exc:
                failed = True
                print(exc, file=sys.stderr)
        elif found.amount is None:
            print(found, file=sys.stderr)
        else:
            a = found.amount
            ends = f"{a.low:f} to {a.high:f}" if a.is_range else f"{a.value:f}"
            print(f"{ends}{'%' if a.kind.value == 'percent' else ''}"
                  f"{' ' + a.currency if a.currency else ''}  ({a})")
            for note in a.notes:
                print(f"  note: {note}")
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
