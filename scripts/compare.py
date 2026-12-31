"""Compare the answers of two versions of the library, one question at a time.

    git archive -o old.tar v0.4.0 src && mkdir old && tar -xf old.tar -C old
    python scripts/compare.py ask old/src questions.jsonl          # the old answers to everything
    python scripts/compare.py ask old/src questions.jsonl 1 find   # to one kind of question
    python scripts/compare.py check questions.jsonl python         # the installed Python package
    cargo build --release --features cli --example answers
    python scripts/compare.py check questions.jsonl target/release/examples/answers   # the core
    python scripts/compare.py check questions.jsonl javascript/tests/answers.mjs   # the npm package

    python scripts/compare.py accept questions.jsonl target/release/examples/answers  # new answers
    python scripts/compare.py ask old/src tests/fixtures/answers.jsonl 42  # every 42nd, for tests

`accept` is for a rule that was changed on purpose. It writes every answer that differs from the
old version's to tests/fixtures/corrected.jsonl, where each can be read in the pull request, and
`ask` then gives that one. After a release that file starts empty again, with the new version as
the old one.

The texts are those of the benchmark and the tests, and made-up ones. Of the messages only the notes
and what a column or the tool says are compared: a reason may name a setting, which each language
does in its own way.
"""

import ast
import collections
import contextlib
import io
import json
import random
import subprocess
import sys
import warnings
from decimal import Decimal
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CORRECTED = ROOT / "tests/fixtures/corrected.jsonl"
if sys.argv[1:2] == ["ask"]:
    sys.path.insert(0, str(Path(sys.argv[2]).resolve()))
if sys.argv[1:2] == ["ask"] or sys.argv[3:4] == ["python"]:
    import pandas as pd

    import amount_wrangler as aw
    from amount_wrangler import tool
    from amount_wrangler.__main__ import main as cli
    from amount_wrangler.pandas import read_column

SETTINGS = [
    {},
    {"scale": "($ in millions, except per share data)"},
    {"scale": "(\u20b9 in crore)"},
    {"scale": "(in Mio. \u20ac)"},
    {"decimal_mark": ","},
    {"decimal_mark": "."},
    {"default_currency": "USD"},
    {"cr": "credit"},
    {"basis": "net"},
]
FORMS = [{}, {"digits": 0}, {"digits": 2}, {"style": "indian"}, {"style": "international"}]
FORMS += [
    {"unit": u, "digits": 2, **more}
    for u in ("one", "K", "M", "bn", "L", "Cr", "trillion")
    for more in (
        {},
        {"rounded_mark": False, "symbol": False},
        {"step_down": True},
        {"unit_name": False},
    )
]
VALUES = [
    "0",
    "-4",
    "0.004",
    "0.5",
    "1.005",
    "0.00996",
    "999.995",
    "1234.5",
    "40000",
    "-99999",
    "250000",
    "1234567.891",
    "99995000",
    "13430567890",
    "2500000000000",
    "123456789012345678",
]


def inputs() -> tuple[list[dict], list[str]]:
    cases, seen = [], {}
    for path in sorted((ROOT / "benchmarks").glob("*.jsonl")):
        for line in path.read_text(encoding="utf-8").splitlines():
            case = json.loads(line)
            cases.append(case)
            seen.update(dict.fromkeys(case[k] for k in ("text", "header", "label") if k in case))
    for path in sorted((ROOT / "python/tests").glob("test_*.py")):
        for node in ast.walk(ast.parse(path.read_text(encoding="utf-8"))):
            if (
                isinstance(node, ast.Constant)
                and isinstance(node.value, str)
                and any(c.isalnum() for c in node.value)
                # Half a surrogate pair cannot be written to a file.
                and not any("\ud800" <= c <= "\udfff" for c in node.value)
            ):
                seen[node.value] = None
    return cases, list(seen)


def made_up(count: int) -> list[str]:
    """Texts that nobody wrote: the parts of amounts, in any order."""
    r = random.Random(7)
    parts = [
        "$",
        "\u20ac",
        "\u20b9",
        "\u00a3",
        "US$",
        "USD",
        "EUR",
        "Rs.",
        "Rs",
        "INR",
        "kr",
        "SEK",
        "R$",
        "z\u0142",
        "R",
        "T\u20ac",
        "TEUR",
        "Euro",
        "million",
        "Million",
        "m",
        "M",
        "MM",
        "mn",
        "bn",
        "B",
        "b",
        "k",
        "K",
        "Cr",
        "CR",
        "cr.",
        "L",
        "l",
        "lakh",
        "crore",
        "T",
        "t",
        "Mio.",
        "Mrd.",
        "Tsd",
        "mil",
        "trillion",
        "(",
        ")",
        "-",
        "\u2013",
        "\u2014",
        "+",
        "~",
        "%",
        "/-",
        ".",
        ",",
        " ",
        "  ",
        "\u00a0",
        "\n",
        "to",
        "and",
        "between",
        "from",
        "approx.",
        "about",
        "over",
        "up to",
        "net",
        "gross",
        "of",
        "in",
        "per share",
        "bps",
        "per cent",
        "basis points",
        "thousand",
        "hundred",
        "000",
        "'000",
        "/",
        "x",
        "shares",
        "except",
        "per",
        "data",
        "millions",
        "lakhs",
        "or more",
        "each",
        "Mill\u00f3n",
        "millones",
        "de",
        "milliers d'euros",
        "d'",
        "par action",
        "pounds",
        "dollars",
        "rupees",
        "The",
        "2024",
        "'",
        "\u00b2",
        "M\u0130LYON",
        "m\u0131llion",
        "\u0131n",
        "\u017f",
    ]
    def number():
        return r.choice(
            [
                str(r.randrange(10)),
                str(r.randrange(10, 1000)),
                f"{r.uniform(0, 100):.{r.randrange(1, 5)}f}",
                f"{r.randrange(1000, 10**9):,}",
                f"{r.randrange(1000, 10**7):,}".replace(",", r.choice(". '\u00a0")),
                f"{r.randrange(1, 100)},{r.randrange(100)}",
                f"{r.randrange(1, 99)},{r.randrange(10, 99)},{r.randrange(100, 999)}",
                f"{r.randrange(1000, 10**6):,}.{r.randrange(100):02}",
                f".{r.randrange(100)}",
                "1.234,56",
                "0.00",
                "007",
                "0",
            ]
        )
    out = []
    for _ in range(count):
        some = [number() if r.random() < 0.4 else r.choice(parts) for _ in range(r.randrange(1, 8))]
        out.append(r.choice(["", " ", " "]).join(some))
    return out


def questions():
    cases, texts = inputs()
    for case in cases:
        settings = {k: case[k] for k in ("label", "default_currency", "decimal_mark") if k in case}
        yield {"ask": "parse", "text": case["text"], "scale": case.get("header"), **settings}
    invented = made_up(12_000)
    for text in texts:
        for settings in SETTINGS:
            yield {"ask": "parse", "text": text, **settings}
        yield {"ask": "header", "text": text}
        yield {"ask": "parse", "text": "42", "scale": "(US$ in millions)", "label": text}
        yield {
            "ask": "parse",
            "text": "42",
            "scale": "(in \u20ac thousands, except share data)",
            "label": text,
        }
        for settings in SETTINGS[:3] + SETTINGS[4:7]:
            yield {"ask": "find", "text": text, **settings}
        yield {"ask": "find", "text": text, "plain": True}
        yield {"ask": "write again", "text": text}
    for i, text in enumerate(invented):
        yield {"ask": "parse", "text": text, **SETTINGS[i % len(SETTINGS)]}
        yield {"ask": "header", "text": text}
        yield {"ask": "find", "text": text, **SETTINGS[i % 5]}
        yield {"ask": "find", "text": f"In 2024 we paid {text}, up from {invented[i - 1]}."}
    for value in VALUES:
        for currency in ("USD", "EUR", "INR", "SEK", None):
            for form in FORMS:
                yield {"ask": "write", "text": value, "currency": currency, "settings": form}
    r = random.Random(3)
    readable = [t for t in dict.fromkeys(texts + invented) if can_read(t)]
    for _ in range(12_000):
        source = r.choice(readable)
        a = aw.parse_amount(source)
        written = r.choice(readable)
        if r.random() < 0.8:  # one that may agree
            try:
                written = aw.format_amount(
                    a, digits=r.randrange(3), unit=r.choice(["M", "bn", "K", None])
                )
            except aw.AmountError:
                continue
            written = written.lstrip("~")
        yield {
            "ask": "agree",
            "text": written,
            "source": source,
            "max_error": r.choice([None, "0.05", "0.001"]),
        }
        yield {"ask": "add", "text": written, "source": source}
    sentences = [t for t in texts if len(t) > 20]
    for text in (
        sentences + [f"It was {a} and {b}" for a, b in zip(invented, reversed(invented), strict=False)][:4000]  # noqa: E501
    ):
        near = [f.text for f in aw.find_amounts(text)][:3] + r.sample(readable, 4)
        yield {"ask": "check", "text": text, "sources": [t for t in near if can_read(t)]}

    yield from columns(cases, readable, r)
    for text in texts + invented[:3000]:
        arguments = {
            "text": text,
            **r.choice(
                [
                    {},
                    {"header": r.choice(HEADERS), "label": r.choice(texts)},
                    {"decimal_mark": ","},
                    {"default_currency": "usd"},
                    {"cr": "credit", "basis": "net"},
                ]
            ),
        }
        yield {"ask": "tool", "text": "", "arguments": arguments}
    for wrong in (
        {},
        {"text": 5},
        {"text": "5", "scale": "x"},
        {"text": "5", "basis": "nett"},
        {"text": "5", "default_currency": "XXX"},
        {"text": "5", "header": None},
    ):
        yield {"ask": "tool", "text": "", "arguments": wrong}
    for text in readable[:400] + ["5L", "x", "-5", "-5 million", "- 5"]:
        for more in (
            [],
            ["--json"],
            ["--to", "million"],
            ["--header", "(US$ in millions)", "--label=Tax"],
        ):
            yield {"ask": "cli", "text": "", "arguments": [text, *more]}
    for wrong in (
        [],
        ["5", "--to", "dozen"],
        ["5", "--currency", "XXX"],
        ["5", "--cr", "x"],
        ["5", "--json", "--to", "million"],
        ["5", "--nothing"],
        ["--", "-5 million"],
        ["5", "--head", "in millions"],
        ["5", "--header"],
    ):
        yield {"ask": "cli", "text": "", "arguments": wrong}


HEADERS = [
    "(US$ in millions, except per share data)",
    "\u20b9 in crore",
    "in Mio. \u20ac",
    "(in thousands)",
]


def columns(cases, readable, r):
    """Columns of real cells under their own header, and of cells that do not belong together."""
    by_header = collections.defaultdict(list)
    for case in cases:
        by_header[case.get("header")].append(case)
    for header, some in by_header.items():
        for i in range(0, len(some), 12):
            part = some[i : i + 12]
            yield {
                "ask": "column",
                "text": "",
                "header": header,
                "name": r.choice([None, "2025", "Amount", header]),
                "cells": [c["text"] for c in part],
                "labels": [c.get("label") for c in part],
            }
    blank = ["", " ", "-", "\u2014", "nil", "N/A", None, "0", "n.a.", 48213.6, 5, -3, 1.234, 0.1]
    names = [
        None,
        "2025",
        "Revenue",
        "Balance (Cr)",
        "EPS ($)",
        "Amount (\u20ac m)",
        "% of total",
        "Employees",
    ]
    labels = [
        None,
        "Tax",
        "Diluted EPS",
        "Revenue",
        "Bluebirds",
        "Employees",
        "Assets (in billions)",
        "Widgets",
    ]
    for _ in range(1500):
        count = r.randrange(0, 9)
        cells = [r.choice(blank) if r.random() < 0.3 else r.choice(readable) for _ in range(count)]
        if r.random() < 0.5:  # that do belong together
            mark = r.choice(["$", "\u20ac", ""])
            cells = [r.choice([*blank, f"{mark}{r.randrange(10**6):,}"]) for _ in range(count)]
        yield {
            "ask": "column",
            "text": "",
            "header": r.choice([None, *HEADERS]),
            "name": r.choice(names),
            "cells": cells,
            "labels": r.choice([None, [r.choice(labels) for _ in cells]]),
        }
    for _ in range(500):
        values = [
            r.choice([0, 5, 999, 48_000, 310_000, 2_500_000, 7e9, 1.5e12, 0.25, -3e7])
            for _ in range(r.randrange(6))
        ]
        yield {
            "ask": "choose",
            "text": "",
            "values": [str(Decimal(str(v))) for v in values],
            "style": r.choice([None, "indian", "international"]),
            "by": r.choice(["largest", "middle"]),
            "names": r.choice(["short", "full"]),
        }


def can_read(text: str) -> bool:
    try:
        aw.parse_amount(text)
    except aw.AmountError:
        return False
    return True


def amount(a):
    return [
        f"{a.low:f}",
        f"{a.high:f}",
        a.kind.value == "percent",
        a.currency,
        list(a.currency_options),
        a.basis.value,
        a.approximate,
        None if a.quantum is None else f"{a.quantum:f}",
        a.confidence,
        list(a.notes),
    ]


def error(e):
    kinds = {
        aw.CurrencyMismatch: "currency",
        aw.BasisMismatch: "basis",
        aw.TypeMismatch: "kind",
        aw.RangeNotSupported: "range",
        aw.NotAnAmount: "refused",
    }
    if isinstance(e, aw.AmbiguousAmount):
        return ["unclear", list(e.readings)]
    return [kinds.get(type(e), "setting")]


def answer(q):
    given = {
        k: q[k]
        for k in ("scale", "label", "default_currency", "decimal_mark", "cr", "basis")
        if q.get(k) is not None
    }
    text, ask = q["text"], q["ask"]
    if ask == "parse":
        return amount(aw.parse_amount(text, **given))
    if ask == "header":
        s = aw.detect_scale(text)
        return s and [s.places, s.currency, list(s.currency_options), list(s.exceptions)]
    if ask == "find":
        return [
            [
                [f.start, f.end],
                f.text,
                f.limit,
                [f.reading.status, f.amount and amount(f.amount), list(f.reading.readings)],
            ]
            for f in aw.find_amounts(text, plain_numbers=q.get("plain", False), **given)
        ]
    if ask == "column":
        column = pd.Series(q["cells"], name=q.get("name"), dtype=object)
        found = read_column(column, q.get("header"), labels=q.get("labels"))
        try:
            _ = found.values
            shared = aw.pandas._shared(found.amounts)
        except aw.AmountError as e:
            shared = error(e)
        return {
            "amounts": [a if a is None else amount(a) for a in found.amounts],
            "issues": [list(row) for row in found.issues[["status", "reason"]].itertuples()],
            "notes": list(found.notes),
            "blank": found.blank,
            "unread": found.unread,
            "places": found.scale and found.scale.places,
            "shared": list(shared),
        }
    if ask == "choose":
        return aw.choose_unit(
            map(Decimal, q["values"]), q.get("style"), by=q["by"], names=q["names"]
        )
    if ask == "tool":
        try:
            return tool.call(q["arguments"])
        except tool.ToolInputError as e:
            return {"wrong": str(e)}
    if ask == "cli":
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            try:
                code = cli(q["arguments"])
            except SystemExit as e:  # up to 0.4.0
                return [e.code, out.getvalue(), ""]
        if code == 2:
            return [code, out.getvalue(), ""]
        return [code, out.getvalue(), err.getvalue()]
    if ask == "check":
        return [
            [[c.found.start, c.found.end], c.status, list(c.sources), list(c.notes)]
            for c in aw.check_text(text, q["sources"], **given)
        ]
    if ask == "agree":
        a = aw.agrees(text, q["source"], max_error=q.get("max_error"))
        return [a.how, None if a.error is None else f"{a.error:f}", list(a.notes)]
    if ask == "add":
        return amount(aw.parse_amount(text) + aw.parse_amount(q["source"]))
    if ask == "write":
        return aw.format_amount(aw.Amount.of(Decimal(text), q.get("currency")), **q["settings"])
    return aw.format_amount(aw.parse_amount(text))


def python(q):
    try:
        return answer(q)
    except (aw.AmountError, ValueError) as e:
        return {"error": error(e)}


#: Messages name a setting as each language writes it.
SAME = [
    ("nothing states no scale or currency", "nothing states a scale or currency"),
    ("pass label= to check", "pass the row's name to check"),
    ("pass scale if that covers", "pass it as the header if that covers"),
    ('pass decimal_mark="." or "," if it is one', 'pass a decimal mark, "." or ",", if it is one'),
    ('so pass decimal_mark="." or ","', 'so pass a decimal mark, "." or ","'),
    ('pass decimal_mark="." or ","', 'pass a decimal mark, "." or ","'),
    ('pass decimal_mark="," if', 'pass "," as the decimal mark if'),
    ('pass cr="crore" or cr="credit"', "say which it is"),
]


def words(value):
    text = json.dumps(value, ensure_ascii=False)
    for python_way, rust_way in SAME:
        text = text.replace(json.dumps(python_way)[1:-1], json.dumps(rust_way)[1:-1])
    return json.loads(text)


def key(question: dict) -> str:
    return json.dumps({k: v for k, v in question.items() if k != "answer"}, sort_keys=True)


def corrected() -> dict[str, dict]:
    if not CORRECTED.exists():
        return {}
    lines = CORRECTED.read_text(encoding="utf-8").splitlines()
    return {key(q): q for q in map(json.loads, lines)}


def ask(_source: str, name: str, step: str = "1", *kinds: str) -> int:
    warnings.simplefilter("ignore")
    since, used = corrected(), 0
    asked = [q for q in questions() if q["ask"] in (kinds or [q["ask"]])][:: int(step)]
    with open(name, "w", encoding="utf-8", newline="\n") as out:
        for q in asked:
            q = {k: v for k, v in q.items() if v is not None}
            known = since.get(key(q))
            used += known is not None
            answer = known["answer"] if known else words(python(q))
            out.write(json.dumps({**q, "answer": answer}, ensure_ascii=False) + "\n")
    print(f"{len(asked)} questions, {used} of them with an answer corrected since")
    return 0


def accept(name: str, program: str) -> int:
    given = Path(name).read_bytes()
    asked = [json.loads(line) for line in given.decode().splitlines()]
    known = set(map(key, asked))
    since = {k: q for k, q in corrected().items() if k in known}
    for q, ours in zip(asked, answers(given, program), strict=True):
        if ours != q["answer"]:
            since[key(q)] = {**q, "answer": ours}
    with CORRECTED.open("w", encoding="utf-8", newline="\n") as out:
        out.writelines(json.dumps(since[k], ensure_ascii=False) + "\n" for k in sorted(since))
    print(f"{len(since)} corrected answers")
    return 0


def answers(given: bytes, program: str) -> list:
    if program == "python":
        warnings.simplefilter("ignore")
        return [words(python(json.loads(line))) for line in given.decode().splitlines()]
    command = ["node"] if program.endswith(".mjs") else []
    command.append(str(Path(program).resolve()))
    run = subprocess.run(command, input=given, capture_output=True)
    if run.returncode:
        raise SystemExit(run.stderr.decode(errors="replace")[-2000:])
    return [json.loads(line) for line in run.stdout.decode().splitlines()]


def check(name: str, program: str) -> int:
    given = Path(name).read_bytes()
    if program.endswith(".mjs"):
        # The npm package has no command line.
        given = b"".join(q for q in given.splitlines(True) if json.loads(q)["ask"] != "cli")
    counts, wrong = collections.Counter(), collections.Counter()
    for line, ours in zip(given.decode().splitlines(), answers(given, program), strict=True):
        q = json.loads(line)
        theirs, kind = q.pop("answer"), q["ask"]
        counts[kind] += 1
        if ours != theirs:
            wrong[kind] += 1
            if wrong[kind] <= 12:
                print(f"{q}\n  was: {theirs}\n  now: {ours}")
    for kind, count in counts.items():
        print(f"{kind:12} {count:7} answers, {wrong[kind]} differ")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    raise SystemExit({"ask": ask, "check": check, "accept": accept}[sys.argv[1]](*sys.argv[2:]))
