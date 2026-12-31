"""Time per cell, best of three runs.

    python benchmarks/speed.py

Compare two versions on the same computer, one straight after the other: the numbers depend on
the machine and on what else it is doing.
"""

from __future__ import annotations

import random
import time
from collections.abc import Callable

from amount_wrangler import detect_scale, diagnose

CELLS = 5_000


def best(run: Callable[[], object], count: int) -> str:
    times = []
    for _ in range(3):
        start = time.perf_counter()
        run()
        times.append(time.perf_counter() - start)
    return f"{min(times) / count * 1e6:8.1f} us each"


def main() -> None:
    pick = random.Random(1)
    plain = [f"{pick.randrange(10**9) / 100:,.2f}" for _ in range(CELLS)]
    shapes = ("US${} million", "({})", "€{}k", "~{} crore", "{}%", "n/a {}")
    mixed = [pick.choice(shapes).format(cell) for cell in plain]
    text = "(US$ in millions, except per share data)"
    header = detect_scale(text)

    print("header        ", best(lambda: [detect_scale(text) for _ in range(1000)], 1000))
    print("plain cells   ", best(lambda: [diagnose(c, scale=header) for c in plain], CELLS))
    print("mixed cells   ", best(lambda: [diagnose(c) for c in mixed], CELLS))
    label = "Revenue from operations"
    print("with row names", best(
        lambda: [diagnose(c, scale=header, label=label) for c in plain], CELLS
    ))
    try:
        import pandas as pd

        from amount_wrangler.pandas import read_column
    except ImportError:
        print("pandas is not installed: columns not timed")
        return
    different = pd.Series(plain)
    repeated = pd.Series((plain[:500] * 200)[:100_000])
    print("column, all different    ", best(lambda: read_column(different, text), CELLS))
    print("column, 500 values x 200 ", best(lambda: read_column(repeated, text), len(repeated)))


if __name__ == "__main__":
    main()
