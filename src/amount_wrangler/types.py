"""The value types, the errors, and the rules for what may be combined with what."""

from __future__ import annotations

import warnings
from collections.abc import Iterable, Iterator, Sequence
from contextlib import contextmanager
from contextvars import ContextVar
from dataclasses import dataclass, field, fields, replace
from decimal import Context, Decimal, Inexact
from enum import Enum
from typing import Any

from .vocab import currency_code, exponent_of

__all__ = [
    "Kind", "Basis", "Amount", "Scale", "total", "strict_mode",
    "AmountError", "ParseError", "NotAnAmount", "AmbiguousAmount", "MismatchError",
    "CurrencyMismatch", "BasisMismatch", "TypeMismatch", "RangeNotSupported",
    "UnspecifiedWarning",
]


class Kind(str, Enum):
    """An amount and a percentage never mix."""

    AMOUNT = "amount"
    PERCENT = "percent"


class Basis(str, Enum):
    """Declared by the caller or written in the text; never inferred from a value."""

    GROSS = "gross"
    NET = "net"
    UNSPECIFIED = "unspecified"


# ---- errors --------------------------------------------------------------------------------


class AmountError(ValueError):
    """Every error this library raises on purpose."""


class ParseError(AmountError):
    """The text gave no single answer."""


class NotAnAmount(ParseError):
    """The text is not one amount."""


class AmbiguousAmount(ParseError):
    """The text has more than one sensible reading. ``readings`` says what they are."""

    def __init__(self, message: str, readings: tuple[str, ...] = ()) -> None:
        super().__init__(message)
        self.readings = readings


class MismatchError(AmountError):
    """Two amounts that do not mean the same thing."""


class CurrencyMismatch(MismatchError):
    pass


class BasisMismatch(MismatchError):
    pass


class TypeMismatch(MismatchError, TypeError):
    pass


class RangeNotSupported(AmountError):
    """A range has no single value, so it cannot be added or ordered."""


class UnspecifiedWarning(UserWarning):
    """Something left unstated was assumed to match. Strict mode raises instead."""


# ---- strictness ----------------------------------------------------------------------------

_STRICT: ContextVar[bool] = ContextVar("amount_wrangler_strict", default=False)


@contextmanager
def strict_mode(on: bool = True) -> Iterator[None]:
    """Inside the block, combining stated with unstated raises instead of warning."""
    token = _STRICT.set(on)
    try:
        yield
    finally:
        _STRICT.reset(token)


# ---- exact decimal arithmetic --------------------------------------------------------------

#: Adding 1E+999999 to 0.01 exactly would need a million digits. Nothing real comes near.
_MAX_DIGITS = 10_000


def exact_add(a: Decimal, b: Decimal) -> Decimal:
    """``a + b`` with no rounding. Python's default context keeps only 28 digits."""
    lowest = min(int(a.as_tuple().exponent), int(b.as_tuple().exponent))
    digits = max(a.adjusted(), b.adjusted()) - lowest + 2
    if digits > _MAX_DIGITS:
        raise AmountError("these amounts are too far apart in size to add exactly")
    return Context(prec=max(digits, 1), traps=[Inexact]).add(a, b)


def shift(number: Decimal, places: int) -> Decimal:
    """``number`` times ten to the ``places``, exact and written out in full."""
    if not number:
        return Decimal(0)
    if not places and number.as_tuple().exponent == 0:
        return number
    sign, digits, exponent = number.as_tuple()
    text = f"{Decimal((sign, digits, int(exponent) + places)):f}"
    if places and "." in text:
        text = text.rstrip("0").rstrip(".")
    return Decimal(text)


def in_strict_mode() -> bool:
    return _STRICT.get()


def _check_currency(of: Amount | Scale) -> None:
    """Known codes only, in capitals: "inr" would not match "INR"."""
    if of.currency is not None and of.currency_options:
        raise ValueError("give a currency or its options, not both")
    if of.currency is not None:
        object.__setattr__(of, "currency", currency_code(of.currency))
    options = tuple(currency_code(code) for code in of.currency_options)
    object.__setattr__(of, "currency_options", options)


def _decimal(value: Decimal | int, name: str) -> Decimal:
    if isinstance(value, bool) or not isinstance(value, (Decimal, int)):
        raise TypeError(
            f"{name} must be a Decimal or an int, not {type(value).__name__}"
            + (": a float has already lost the exact value" if isinstance(value, float) else "")
        )
    number = Decimal(value)
    if not number.is_finite():
        raise ValueError(f"{name} must be a finite number, got {value}")
    return number


# ---- Amount --------------------------------------------------------------------------------


@dataclass(frozen=True, slots=True)
class Amount:
    """One amount, one percentage, or a range of either.

    ``low`` and ``high`` are equal unless a range was written. ``==`` compares what the amount
    means, so ``5.2 Cr`` equals ``52 million``; how it was written (``quantum``, ``text``) and
    how sure the reading is (``confidence``, ``notes``) do not count.
    """

    low: Decimal
    high: Decimal
    kind: Kind = Kind.AMOUNT
    #: ISO code, or None when it was not written or is shared by several countries.
    currency: str | None = None
    #: What a shared mark could be: ``$`` gives USD, SGD, AUD and others.
    currency_options: tuple[str, ...] = ()
    basis: Basis = Basis.UNSPECIFIED
    approximate: bool = False
    #: Size of the last digit written: 1000000 for "5.0 Cr", 10000000 for "5 Cr".
    quantum: Decimal | None = field(default=None, compare=False)
    #: 1.0 when everything was written, 0.8 when something was assumed, 0.5 when part is open.
    confidence: float = field(default=1.0, compare=False)
    #: What was assumed or left open, in words.
    notes: tuple[str, ...] = field(default=(), compare=False)
    text: str = field(default="", compare=False)

    def __post_init__(self) -> None:
        object.__setattr__(self, "low", _decimal(self.low, "low"))
        object.__setattr__(self, "high", _decimal(self.high, "high"))
        object.__setattr__(self, "kind", Kind(self.kind))
        object.__setattr__(self, "basis", Basis(self.basis))
        if self.low > self.high:
            raise ValueError(f"low {self.low} is above high {self.high}")
        _check_currency(self)
        if self.kind is Kind.PERCENT and (self.currency or self.currency_options):
            raise ValueError("a percentage has no currency")

    @classmethod
    def of(
        cls, value: Decimal | int, currency: str | None = None,
        basis: Basis | str = Basis.UNSPECIFIED, kind: Kind | str = Kind.AMOUNT,
    ) -> Amount:
        """An amount from a number you already have."""
        number = _decimal(value, "value")
        return cls(number, number, Kind(kind), currency, basis=Basis(basis))

    def _with_value(self, value: Decimal, text: str) -> Amount:
        """A copy with another value, for the parser: nothing is checked again."""
        new = object.__new__(Amount)
        _LOW(new, value)
        _HIGH(new, value)
        _TEXT(new, text)
        _KIND(new, self.kind)
        _CURRENCY(new, self.currency)
        _OPTIONS(new, self.currency_options)
        _BASIS(new, self.basis)
        _APPROXIMATE(new, self.approximate)
        _QUANTUM(new, self.quantum)
        _CONFIDENCE(new, self.confidence)
        _NOTES(new, self.notes)
        return new

    @property
    def is_range(self) -> bool:
        return self.low != self.high

    @property
    def value(self) -> Decimal:
        """The number. A range has two, so it raises: use ``low`` and ``high``."""
        if self.is_range:
            raise RangeNotSupported(
                f"{self._short()} is a range with no single value; use .low and .high"
            )
        return self.low

    def to(self, scale: str) -> Decimal:
        """The value counted in ``scale``: ``€1.2bn`` to ``"million"`` is ``Decimal('1200')``."""
        name = scale.strip().lower()
        if self.kind is Kind.PERCENT:
            if name in ("%", "percent"):
                return self.value
            if name in ("bps", "bp", "basis points"):
                return shift(self.value, 2)
            raise TypeMismatch(f"a percentage cannot be counted in {scale!r}")
        places = exponent_of(scale)
        if places is None:
            raise ValueError(f"unknown scale {scale!r}: use thousand, million, billion, crore, ...")
        return shift(self.value, -places)

    # ---- combining --------------------------------------------------------------------

    def __add__(self, other: object) -> Amount:
        return _combine(self, _amount(other, "add"), "add")

    def __radd__(self, other: object) -> Amount:
        # sum() starts from the int 0.
        if type(other) is int and other == 0:
            return self
        return _combine(_amount(other, "add"), self, "add")

    def __sub__(self, other: object) -> Amount:
        right = _amount(other, "subtract")
        return _combine(self, right, "subtract")

    def __neg__(self) -> Amount:
        value = self.value
        # Not -value: that rounds to the caller's decimal precision.
        value = value.copy_negate() if value else value
        return replace(self, low=value, high=value)

    def __abs__(self) -> Amount:
        return -self if self.value < 0 else self

    def __lt__(self, other: object) -> bool:
        a, b = _comparable(self, other)
        return a < b

    def __le__(self, other: object) -> bool:
        a, b = _comparable(self, other)
        return a <= b

    def __gt__(self, other: object) -> bool:
        a, b = _comparable(self, other)
        return a > b

    def __ge__(self, other: object) -> bool:
        a, b = _comparable(self, other)
        return a >= b

    def __str__(self) -> str:
        from .format import format_amount

        return format_amount(self)

    def _short(self) -> str:
        return repr(self.text) if self.text else str(self)


#: The setters of the slots themselves, since a frozen class refuses "new.low = value".
(
    _LOW, _HIGH, _KIND, _CURRENCY, _OPTIONS, _BASIS, _APPROXIMATE, _QUANTUM, _CONFIDENCE, _NOTES,
    _TEXT,
) = (Amount.__dict__[f.name].__set__ for f in fields(Amount))


def _amount(other: object, verb: str) -> Amount:
    if isinstance(other, Amount):
        return other
    raise TypeMismatch(
        f"cannot {verb} a plain {type(other).__name__} and an amount: "
        "wrap the number with Amount.of(...) so its currency and basis are stated"
    )


def _comparable(a: Amount, other: object) -> tuple[Decimal, Decimal]:
    b = _amount(other, "compare")
    _agree(a, b, "compare")
    return a.value, b.value


def _combine(a: Amount, b: Amount, verb: str) -> Amount:
    currency, options, basis, notes = _agree(a, b, verb)
    right = b.value if verb == "add" else b.value.copy_negate()
    result = exact_add(a.value, right)
    known = [q for q in (a.quantum, b.quantum) if q is not None]
    return Amount(
        result, result, a.kind, currency, options, basis,
        approximate=a.approximate or b.approximate,
        # A sum is only as fine as its coarsest part.
        quantum=max(known) if known else None,
        confidence=min(a.confidence, b.confidence, 0.8 if notes else 1.0),
        notes=tuple(dict.fromkeys((*a.notes, *b.notes, *notes))),
    )


def _agree(
    a: Amount, b: Amount, verb: str
) -> tuple[str | None, tuple[str, ...], Basis, list[str]]:
    """What both amounts agree on, or the mismatch. Whatever only one of them states is taken
    to hold for the other, with a note and a warning, or an error in strict mode."""
    if a.kind is not b.kind:
        raise TypeMismatch(f"cannot {verb} a percentage and an amount")
    for one in (a, b):
        if one.is_range:
            raise RangeNotSupported(f"cannot {verb} the range {one._short()}")
    notes: list[str] = []

    first, second = currencies(a), currencies(b)
    shared = narrow(first, second)
    if first and second:
        if not shared:
            raise CurrencyMismatch(
                f"cannot {verb} {_names(first)} and {_names(second)} amounts"
            )
        if set(first) != set(second):
            _assume(notes, CurrencyMismatch,
                    f"{_names(max(first, second, key=len))} was taken as {_names(shared)}")
    elif shared:
        _assume(notes, CurrencyMismatch,
                f"one amount has no currency; it was taken as {_names(shared)}")

    basis = _one_basis(a.basis, b.basis)
    if basis is None:
        raise BasisMismatch(f"cannot {verb} {a.basis.value} and {b.basis.value} amounts")
    if a.basis is not b.basis:
        _assume(notes, BasisMismatch,
                f"one amount does not say gross or net; it was taken as {basis.value}")

    for note in notes:
        # Up through _agree, _combine or _comparable, and the operator, to the caller's line.
        warnings.warn(note, UnspecifiedWarning, stacklevel=4)
    if len(shared) == 1:
        return shared[0], (), basis, notes
    return None, shared, basis, notes


def _assume(notes: list[str], error: type[MismatchError], note: str) -> None:
    if _STRICT.get():
        raise error(f"strict mode: {note}")
    notes.append(note)


def currencies(of: Amount | Scale) -> tuple[str, ...]:
    """What the currency can be; empty if nothing states one."""
    return (of.currency,) if of.currency else of.currency_options


def narrow(a: tuple[str, ...], b: tuple[str, ...]) -> tuple[str, ...]:
    """What two currencies can both be. Empty if they are different, or if neither is stated."""
    return tuple(c for c in a if c in b) if a and b else a or b


def _one_basis(a: Basis, b: Basis) -> Basis | None:
    """The basis two amounts share, one that states none taking the other's; None if they differ."""
    if a is b or b is Basis.UNSPECIFIED:
        return a
    return b if a is Basis.UNSPECIFIED else None


def one_meaning(rows: Sequence[tuple[Any, Amount]]) -> tuple[str, ...]:
    """The currencies that every amount in a column can be, each given with its row's name.

    The rules of ``+`` for many amounts at once: raises :class:`MismatchError`, naming the rows,
    where adding them would. Ranges are allowed, since nothing is added.
    """
    percent = [i for i, a in rows if a.kind is Kind.PERCENT]
    if percent and len(percent) < len(rows):
        raise TypeMismatch(f"percentages (rows {_rows(percent)}) among amounts")
    shared: tuple[str, ...] = ()
    basis: Basis | None = Basis.UNSPECIFIED
    unstated, no_basis = [], []
    stated: dict[str, Any] = {}
    for i, a in rows:
        mine = currencies(a)
        met = narrow(shared, mine)
        if shared and mine and not met:
            raise CurrencyMismatch(
                f"row {stated['currency']!r} is in {_names(shared)} and row {i!r} in {_names(mine)}"
            )
        shared = met
        if mine:
            stated.setdefault("currency", i)
        else:
            unstated.append(i)
        basis = _one_basis(basis or Basis.UNSPECIFIED, a.basis)
        if basis is None:
            raise BasisMismatch(
                f"row {stated['basis']!r} and row {i!r}: one is gross and the other net"
            )
        if a.basis is Basis.UNSPECIFIED:
            no_basis.append(i)
        else:
            stated.setdefault("basis", i)
    if _STRICT.get():
        if shared and unstated:
            raise CurrencyMismatch(f"strict mode: no currency in rows {_rows(unstated)}")
        if basis is not Basis.UNSPECIFIED and no_basis:
            raise BasisMismatch(f"strict mode: neither gross nor net in rows {_rows(no_basis)}")
    return shared


def _rows(names: list[Any]) -> str:
    shown = ", ".join(repr(name) for name in names[:3])
    return shown + (f" and {len(names) - 3} more" if len(names) > 3 else "")


def _names(codes: tuple[str, ...]) -> str:
    if len(codes) == 1:
        return codes[0]
    return f"an open currency ({', '.join(codes[:3])}{', ...' if len(codes) > 3 else ''})"


def total(amounts: Iterable[Amount], *, strict: bool | None = None) -> Amount:
    """The sum, refusing amounts that do not mean the same thing."""
    items = list(amounts)
    if not items:
        raise ValueError("nothing to add up: an empty total has no currency or basis")
    with strict_mode(_STRICT.get() if strict is None else strict):
        result = _amount(items[0], "add")
        for item in items[1:]:
            # Not ``+``: this way a warning points at the line that called total().
            result = _combine(result, _amount(item, "add"), "add")
    return result


# ---- Scale ---------------------------------------------------------------------------------


@dataclass(frozen=True, slots=True)
class Scale:
    """What a table header says about the numbers under it: ``(US$ in millions)``."""

    multiplier: int
    currency: str | None = None
    currency_options: tuple[str, ...] = ()
    #: What the header leaves out, as written: ``("per share data",)``.
    exceptions: tuple[str, ...] = ()
    text: str = field(default="", compare=False)

    def __post_init__(self) -> None:
        _check_currency(self)
        digits = str(self.multiplier)
        if type(self.multiplier) is not int or digits.strip("0") != "1" or digits[0] != "1":
            raise ValueError(f"multiplier must be 1, 10, 100, ..., got {self.multiplier!r}")

    @property
    def places(self) -> int:
        """The power of ten: 6 for million."""
        return len(str(self.multiplier)) - 1

    def apply(
        self, cell: str | int | Decimal, *, label: str | None = None,
        basis: Basis | str | None = None, default_currency: str | None = None,
        decimal_mark: str | None = None, cr: str | None = None,
    ) -> Amount:
        """Read one cell under this header. ``label`` is the row's name, which decides
        whether an exception such as "except per share data" covers it. The other settings are
        those of :func:`parse_amount`."""
        from .parse import parse_amount

        if not isinstance(cell, str):
            # In a number the dot is the decimal point.
            cell, decimal_mark = f"{_decimal(cell, 'cell'):f}", "."
        return parse_amount(
            cell, scale=self, label=label, basis=basis, default_currency=default_currency,
            decimal_mark=decimal_mark, cr=cr,
        )
