"""Time the three languages, and the last version written in Python, on the same inputs.

    pip install --target old amount-wrangler==0.4.0
    cargo build --release --features amount-wrangler/tool --example speed
    python benchmarks/languages.py old target/release/examples/speed

It times the installed Python package and the built npm package in `javascript`. The four take
turns, each time in a new process, and the best of all turns counts, since other programs slow
down one or the other.

Each time is for texts that were not seen before. The Python and JavaScript packages remember the
rows they have read, so where every row differs they get new names each time; the memories of 0.4.0
are emptied.
"""

import contextlib
import gc
import json
import random
import subprocess
import sys
import tempfile
import time
import warnings
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
N = 3000
ROUNDS = 2
SECONDS = 0.3


def inputs() -> dict:
    r = random.Random(2)
    u = r.uniform

    def whole():
        return r.randrange(1000, 99_999_999)

    forms = [
        lambda: f"${u(1, 999):.1f}M",
        lambda: f"\u20ac{u(1, 999):.2f}bn",
        lambda: f"${whole():,}",
        lambda: f"({whole():,})",
        lambda: f"{u(1, 999):.1f} million",
        lambda: f"\u00a3{u(1, 999):.0f}k",
        lambda: f"USD {u(1, 999):.2f} mn",
        lambda: f"{u(1, 99):.1f}%",
        lambda: f"{whole()}",
        lambda: f"\u20ac1.{r.randrange(100, 999)},{r.randrange(10, 99)}",
        lambda: f"\u20b9{u(1, 99):.2f} crore",
    ]

    def mixed():
        return r.choice(forms)()

    cells = [f"{r.randrange(1000, 9_999_999):,}" for _ in range(N)]
    names = [f"Revenue from segment {i}" for i in range(60)]
    texts, headers = [], []
    for path in sorted((ROOT / "benchmarks").glob("*.jsonl")):
        for line in path.read_text(encoding="utf-8").splitlines():
            case = json.loads(line)
            headers.append(case.get("header") or "")
            texts.append(case.get("label") or "")
    headers = [h for h in dict.fromkeys(headers) if h]
    said = [
        "Revenue rose {} to {} in 2025.",
        "It paid {} for the plant, net of {} in grants.",
        "Of the total, {} is due within a year and about {} after that.",
        "Net income was {}, or {} of sales, against a plan of 12,000 units.",
    ]
    sentences = [r.choice(said).format(mixed(), mixed()) for _ in range(N)]
    clear = [f"US${u(1, 999):.2f} million" for _ in range(N)]
    return {
        "amounts, mixed": ["read", [mixed() for _ in range(N)]],
        "amounts, ranges": [
            "read",
            [f"${r.randrange(1, 99)}-{r.randrange(100, 999)}k" for _ in range(N)],
        ],
        "not amounts": [
            "read",
            [
                r.choice(["n/a", "-", "Q3 2025", "5 million units", "over $5M", "1.234"])
                for _ in range(N)
            ],
        ],
        "cells under a header": ["cells", "(US$ in millions)", [[c, None] for c in cells]],
        "cells, 60 row names": [
            "cells",
            "(US$ in millions, except per share data)",
            [[c, names[i % 60]] for i, c in enumerate(cells)],
        ],
        "cells, all rows different": [
            "cells",
            "(US$ in millions, except per share data)",
            [[c, "Revenue from " + "".join(r.choices("abcdefgh", k=9))] for c in cells],
        ],
        "headers, all different": ["headers", headers],
        "sentences, find": ["find", sentences],
        "one text of 200 KB, find": ["find", [" ".join(sentences)]],
        "sentences, check": ["check", sentences[:1000], clear[:50]],
        "write": ["write", clear],
        "compare two amounts": ["agrees", clear],
    }


def python_job(job):
    import amount_wrangler as aw
    from amount_wrangler import AmountError, parse_amount

    kind, data = job[0], job[-1]
    if kind == "read":

        def run():
            for text in data:
                with contextlib.suppress(AmountError):
                    parse_amount(text)
    elif kind == "cells":

        def run():
            for cell, label in data:
                with contextlib.suppress(AmountError):
                    parse_amount(cell, scale=job[1], label=label)
    elif kind == "headers":

        def run():
            for text in data:
                with contextlib.suppress(AmountError):
                    aw.detect_scale(text)
    elif kind == "find":

        def run():
            for text in data:
                aw.find_amounts(text)
    elif kind == "check":
        sources = [parse_amount(s) for s in job[2]]

        def run():
            for text in job[1]:
                aw.check_text(text, sources)
    else:
        amounts = [parse_amount(s) for s in data]

        def run():
            for i, a in enumerate(amounts):
                aw.format_amount(a, digits=1) if kind == "write" else aw.agrees(a, amounts[i - 1])

    return run


def forget() -> None:
    for name, module in list(sys.modules.items()):
        if name.startswith("amount_wrangler"):
            for value in list(vars(module).values()):
                if hasattr(value, "cache_clear"):
                    value.cache_clear()
            if hasattr(module, "_FORMS"):
                module._FORMS.clear()
    gc.collect()


def timed(run) -> float:
    start = time.perf_counter()
    run()
    return time.perf_counter() - start


def renamed(job, turn: int):
    """The job with new names for its rows, if they all differ."""
    if job[0] != "cells" or len({label for _, label in job[2]}) < N / 2:
        return job
    return [*job[:2], [[cell, f"{label} {chr(97 + turn % 26)}{turn}"] for cell, label in job[2]]]


def one_in_python(path: str, name: str) -> None:
    """In a process of its own: the first run, and the best one."""
    warnings.simplefilter("ignore")
    job = json.loads(Path(path).read_text(encoding="utf-8"))[name]
    first = best = timed(python_job(job))
    turn, enough = 0, time.perf_counter() + SECONDS
    while time.perf_counter() < enough:
        turn += 1
        run = python_job(renamed(job, turn))
        forget()
        best = min(best, timed(run))
    print(json.dumps([first, best]))


def main(old: str, rust: str) -> None:
    sys.stdout.reconfigure(encoding="utf-8")
    jobs = inputs()
    source = str(Path(old).resolve())
    programs = {
        "Python 0.4.0": [sys.executable, __file__, "--one", source],
        "Python": [sys.executable, __file__, "--one", ""],
        "JavaScript": ["node", str(ROOT / "javascript/scripts/speed.mjs")],
        "Rust": [str(Path(rust).resolve())],
    }

    def last(command) -> list[float]:
        run = subprocess.run(command, capture_output=True, text=True, check=True)
        return json.loads(run.stdout.splitlines()[-1])

    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "inputs.json"
        path.write_text(json.dumps(jobs), encoding="utf-8")
        print(f"| milliseconds | calls | {' | '.join(programs)} |")
        print("|---|--:|" + "--:|" * len(programs))
        for name, job in jobs.items():
            turns = [
                [last([*command, str(path), name]) for command in programs.values()]
                for _ in range(ROUNDS)
            ]
            times = [min(turn[i][1] for turn in turns) for i in range(len(programs))]
            calls = len(job[1] if job[0] == "check" else job[-1])
            cells = " | ".join(f"{t * 1e3:.1f}" for t in times)
            print(f"| {name} | {calls:,} | {cells} |", flush=True)


if __name__ == "__main__":
    if sys.argv[1] == "--one":
        if sys.argv[2]:
            sys.path.insert(0, sys.argv[2])
        one_in_python(*sys.argv[3:])
    else:
        main(*sys.argv[1:])
