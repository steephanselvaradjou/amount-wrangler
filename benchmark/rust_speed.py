"""Time the Python library and this one on the same inputs.

    cargo build --release --example speed
    python benchmark/rust_speed.py . target/release/examples/speed

`.` is this repository. The two take turns, each time in a new process, and the best of all
turns counts, since other programs slow down one or the other.

First: the first run in a process, with everything that is set up or remembered on the way.
New: texts not seen before. Python remembers what it has read, so before each of these runs its
memories are emptied; what it has compiled stays. Rust remembers nothing, and is always "new".
Seen: Python once more on the very same texts.
"""

import contextlib
import functools
import gc
import json
import random
import re
import subprocess
import sys
import tempfile
import time
import warnings
from pathlib import Path

ROOT = Path(sys.argv[1]).resolve()
sys.path.insert(0, str(ROOT / "src"))
print = functools.partial(print, flush=True)  # noqa: A001
N = 3000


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
    for path in sorted((ROOT / "benchmark").glob("*.jsonl")):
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


def one_in_python(path: str, name: str) -> None:
    """In a process of its own: the first run, the best after forgetting, and the best without."""
    warnings.simplefilter("ignore")
    job = json.loads(Path(path).read_text(encoding="utf-8"))[name]
    run = python_job(job)
    forget()
    re.purge()
    first = timed(run)
    again, enough = first, time.perf_counter() + 0.6
    while time.perf_counter() < enough:
        forget()
        again = min(again, timed(run))
    same = min(timed(run) for _ in range(3))
    print(json.dumps([first, again, same]))


ROUNDS = 4


def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8")
    jobs = inputs()
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "inputs.json"
        path.write_text(json.dumps(jobs), encoding="utf-8")
        program = str(Path(sys.argv[2]).resolve())
        def last(command):
            return json.loads(
                    subprocess.run(command, capture_output=True, text=True, check=True).stdout.splitlines()[  # noqa: E501
                        -1
                    ]
                )
        def empty(command):
            return min(
                    timed(lambda: subprocess.run(command, check=True)) for _ in range(6)
                )
        print(
            "| milliseconds | calls | Python, first | new | seen | Rust, first | new "
            "| Rust is faster |\n|---|--:|--:|--:|--:|--:|--:|--:|"
        )
        for name, job in jobs.items():
            turns = [
                (
                    last([sys.executable, __file__, str(ROOT), str(path), name]),
                    last([program, str(path), name]),
                )
                for _ in range(ROUNDS)
            ]
            first, new, seen = map(min, zip(*(t[0] for t in turns), strict=False))
            rust_first, rust = map(min, zip(*(t[1] for t in turns), strict=False))
            calls = len(job[1] if job[0] == "check" else job[-1])
            times = " | ".join(f"{t * 1e3:.1f}" for t in (first, new, seen, rust_first, rust))
            print(f"| {name} | {calls:,} | {times} | {new / rust:.0f}x |")
        python = empty(
            [
                sys.executable,
                "-c",
                f"import sys; sys.path.insert(0, {str(ROOT / 'src')!r})\n"
                "import amount_wrangler; amount_wrangler.parse_amount('$5M')",
            ]
        )
        bare = empty([sys.executable, "-c", "pass"])
        print(
            f"\nA new process that reads one amount: Python {python * 1e3:.0f} ms "
            f"({bare * 1e3:.0f} of them Python itself), Rust {empty([program]) * 1e3:.0f} ms"
        )


if __name__ == "__main__":
    one_in_python(*sys.argv[2:]) if len(sys.argv) == 4 else main()
