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

from .agree import Agreement, agrees, find_agreeing
from .check import Checked, check_text
from .find import Found, find_amounts
from .format import choose_unit, format_amount, format_header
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

__version__ = "0.4.0"

#: ``amount_wrangler.format(...)``, the same function under its short name.
format = format_amount

# ``format`` is left out, so ``import *`` does not replace the built-in.
__all__ = [
    "parse_amount", "detect_scale", "diagnose", "format_amount", "total", "strict_mode",
    "agrees", "find_agreeing", "choose_unit", "format_header", "find_amounts", "check_text",
    "Agreement", "Checked", "Found",
    "Amount", "Scale", "Diagnostic", "Kind", "Basis",
    "AmountError", "ParseError", "NotAnAmount", "AmbiguousAmount", "MismatchError",
    "CurrencyMismatch", "BasisMismatch", "TypeMismatch", "RangeNotSupported",
    "UnspecifiedWarning", "__version__",
]
