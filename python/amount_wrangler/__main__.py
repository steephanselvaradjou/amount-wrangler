"""``amount-wrangler "$5.2M"``: read amounts from the command line.

The program is the one of the Rust package, compiled into this one.
"""

from __future__ import annotations

import sys

from . import _core


def main(argv: list[str] | None = None) -> int:
    """0 when every amount was read, 1 when any was not, 2 for a wrong option."""
    for stream in (sys.stdout, sys.stderr):
        # Windows consoles default to a code page without some currency signs.
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    out, err, code = _core.command_line(sys.argv[1:] if argv is None else argv)
    sys.stderr.write(err)
    sys.stdout.write(out)
    return code


if __name__ == "__main__":
    raise SystemExit(main())
