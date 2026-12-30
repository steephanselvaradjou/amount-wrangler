"""amount-wrangler: messy business amounts to exact values, and no mixing of amounts that do
not mean the same thing.

    >>> from amount_wrangler import parse_amount, detect_scale
    >>> parse_amount("US$2.5bn").value
    Decimal('2500000000')
    >>> parse_amount("€1.234,56").value
    Decimal('1234.56')
    >>> detect_scale("(US$ in millions)").apply("391,035").value
    Decimal('391035000000')
"""

from ._api import (
    agrees,
    check_text,
    choose_unit,
    detect_scale,
    diagnose,
    find_agreeing,
    find_amounts,
    format_amount,
    format_header,
    parse_amount,
    total,
)
from ._core import Amount, Scale, __version__
from ._types import (
    Agreement,
    AmbiguousAmount,
    AmountError,
    Basis,
    BasisMismatch,
    Checked,
    CurrencyMismatch,
    Diagnostic,
    Found,
    Kind,
    MismatchError,
    NotAnAmount,
    Note,
    ParseError,
    RangeNotSupported,
    TypeMismatch,
    UnspecifiedWarning,
    as_dataclasses,
    strict_mode,
)

as_dataclasses(Amount, Scale)

#: ``amount_wrangler.format(...)``, the same function under its short name.
format = format_amount

# ``format`` is left out, so ``import *`` does not replace the built-in.
__all__ = [
    "parse_amount", "detect_scale", "diagnose", "format_amount", "total", "strict_mode",
    "agrees", "find_agreeing", "choose_unit", "format_header", "find_amounts", "check_text",
    "Agreement", "Checked", "Found",
    "Amount", "Scale", "Diagnostic", "Note", "Kind", "Basis",
    "AmountError", "ParseError", "NotAnAmount", "AmbiguousAmount", "MismatchError",
    "CurrencyMismatch", "BasisMismatch", "TypeMismatch", "RangeNotSupported",
    "UnspecifiedWarning", "__version__",
]

for _name in __all__:
    # Errors and pickles name the place that is meant to last, and not where a class is written.
    if isinstance(globals()[_name], type):
        globals()[_name].__module__ = __name__
del _name
