"""amount-wrangler: messy business amounts to exact values, and no mixing of amounts that do
not mean the same thing.

    >>> from amount_wrangler import parse_amount, detect_scale
    >>> parse_amount("₹5.2 Cr").value
    Decimal('52000000')
    >>> parse_amount("₹5.2 Cr") == parse_amount("₹52 million")
    True
    >>> detect_scale("Revenue (₹ in crore)").apply("48,213.60").value
    Decimal('482136000000')
"""

from .format import format_amount
from .header import detect_scale
from .parse import Diagnostic, diagnose, parse_amount
from .types import (
    AmbiguousAmount,
    Amount,
    AmountError,
    Basis,
    BasisMismatch,
    CurrencyMismatch,
    Kind,
    MismatchError,
    NotAnAmount,
    ParseError,
    RangeNotSupported,
    Scale,
    TypeMismatch,
    UnspecifiedWarning,
    strict_mode,
    total,
)

__version__ = "0.1.0"

#: ``amount_wrangler.format(...)``, the same function under its short name.
format = format_amount

# ``format`` is left out, so ``import *`` does not replace the built-in.
__all__ = [
    "parse_amount", "detect_scale", "diagnose", "format_amount", "total", "strict_mode",
    "Amount", "Scale", "Diagnostic", "Kind", "Basis",
    "AmountError", "ParseError", "NotAnAmount", "AmbiguousAmount", "MismatchError",
    "CurrencyMismatch", "BasisMismatch", "TypeMismatch", "RangeNotSupported",
    "UnspecifiedWarning", "__version__",
]
