"""List every answer that differs between two versions of the library.

A release must not change an answer without saying so. This reads every text, header and row name
in the benchmark, and every short string in the test files, under several settings and with two
source trees, and prints each one whose value, currency, basis, confidence or refusal differs. It
also looks for amounts inside each text, and writes amounts of many sizes in many forms.

    # the source of the last release, beside the working tree
    git archive -o old.tar v0.1.0 src && mkdir old && tar -xf old.tar -C old
    python scripts/answer_sweep.py old/src src

Exit status 0 when nothing differs, 1 otherwise. Every difference must be read, and listed in the
changelog under a heading that says it changes answers, before a release.
"""

from __future__ import annotations

import ast
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Run inside a child process, so each tree is imported on its own.
_CHILD = r"""
import json, sys
sys.path.insert(0, sys.argv[1])
from decimal import Decimal
import amount_wrangler
from amount_wrangler import Amount, AmountError, detect_scale, format_amount, parse_amount
SETTINGS = {
    "": {},
    "in millions": {"scale": "($ in millions, except per share data)"},
    "in crore": {"scale": "(\u20b9 in crore)"},
    "comma": {"decimal_mark": ","},
    "USD": {"default_currency": "USD"},
    "credit": {"cr": "credit"},
}
def amount(text, **settings):
    try:
        a = parse_amount(text, **settings)
    except AmountError:
        return "refused"
    except Exception as e:  # a crash is an answer too
        return "raised " + type(e).__name__
    return show(a)
def show(a):
    ends = f"{a.low:f}" + (f" to {a.high:f}" if a.is_range else "")
    marks = "% " * (a.kind.value == "percent") + "~ " * a.approximate
    return f"{ends} {marks}{a.currency or '/'.join(a.currency_options) or '-'} {a.basis.value}" \
           f" {a.confidence}"
def header(text):
    try:
        s = detect_scale(text)
    except AmountError:
        return "refused"
    except Exception as e:
        return "raised " + type(e).__name__
    return s and f"{s.places} {s.currency or '/'.join(s.currency_options) or '-'} {s.exceptions}"
def found(text, **settings):
    try:
        all_found = amount_wrangler.find_amounts(text, **settings)
    except Exception as e:
        return "raised " + type(e).__name__
    return "; ".join(
        f"{f.start}-{f.end} {f.limit} " + (show(f.amount) if f.amount else f.reading.status)
        for f in all_found
    )
def written(value, currency, settings):
    try:
        return format_amount(Amount.of(Decimal(value), currency), **settings)
    except Exception as e:
        return "raised " + type(e).__name__
cases, texts = json.load(sys.stdin)
out = {}
FORMS = [{}, {"digits": 0}, {"digits": 2}, {"style": "indian"}, {"style": "international"}]
FORMS += [{"unit": u, "digits": 2, **more} for u in ("one", "K", "M", "bn", "L", "Cr")
          for more in ({}, {"rounded_mark": False, "symbol": False}, {"step_down": True})]
VALUES = ["0", "-4", "0.004", "0.5", "1.005", "999.995", "1234.5", "40000", "-99999", "250000",
          "1234567.891", "99995000", "13430567890", "2500000000000"]
for value in VALUES:
    for currency in ("USD", "EUR", "INR", None):
        for form in FORMS:
            out[f"write {value} {currency} {form}"] = written(value, currency, form)
if hasattr(amount_wrangler, "find_amounts"):  # since 0.3.0
    for text in texts:
        for name in ("", "USD", "comma"):
            out[f"in the text {text!r} {name}".strip()] = found(text, **SETTINGS[name])
for text in texts:
    for name, settings in SETTINGS.items():
        out[f"{text!r} {name}".strip()] = amount(text, **settings)
    out[f"header {text!r}"] = header(text)
    out[f"row {text!r}"] = amount("42", scale="(US$ in millions)", label=text)
for c in cases:
    out[f"case {c}"] = amount(
        c["text"], scale=c.get("header"), label=c.get("label"),
        default_currency=c.get("default_currency"),
    )
json.dump(out, sys.stdout)
"""


def inputs() -> tuple[list[dict[str, str]], list[str]]:
    cases = []
    seen: dict[str, None] = {}
    for path in sorted((ROOT / "benchmark").glob("*.jsonl")):
        for line in path.read_text(encoding="utf-8").splitlines():
            case = json.loads(line)
            keys = [k for k in ("text", "header", "label", "default_currency") if k in case]
            cases.append({k: case[k] for k in keys})
            seen.update(dict.fromkeys(case[k] for k in keys if k != "default_currency"))
    for path in sorted((ROOT / "tests").glob("test_*.py")):
        for node in ast.walk(ast.parse(path.read_text(encoding="utf-8"))):
            if (
                isinstance(node, ast.Constant) and isinstance(node.value, str)
                and len(node.value) <= 120 and any(c.isalnum() for c in node.value)
            ):
                seen[node.value] = None
    return cases, list(seen)


def answers(source: str, given: str) -> dict[str, str]:
    run = subprocess.run(
        [sys.executable, "-I", "-X", "utf8", "-c", _CHILD, source],
        input=given, capture_output=True, text=True, encoding="utf-8", check=True,
    )
    result: dict[str, str] = json.loads(run.stdout)
    return result


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print(__doc__)
        return 2
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    cases, texts = inputs()
    given = json.dumps([cases, texts])
    old, new = (answers(str(Path(a).resolve()), given) for a in argv)
    changed = [k for k in old if k in new and old[k] != new[k]]
    for k in changed:
        print(f"{k}\n  was: {old[k]}\n  now: {new[k]}")
    print(f"{len(texts)} texts and {len(cases)} cases, {len(old)} answers: {len(changed)} differ")
    return 1 if changed else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
