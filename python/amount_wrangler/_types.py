"""The errors, the small types, and what the functions return.

``Amount`` and ``Scale`` are classes of the Rust core, which looks up the errors, ``Note``,
``Kind``, ``Basis`` and ``STRICT`` here by their names.
"""

from __future__ import annotations

from collections.abc import Iterator
from contextlib import contextmanager
from contextvars import ContextVar
from dataclasses import dataclass, field
from decimal import Decimal
from enum import Enum
from typing import TYPE_CHECKING, Any

if TYPE_CHECKING:
    from ._core import Amount


class Kind(str, Enum):  # noqa: UP042 -- StrEnum prints another way
    """An amount and a percentage never mix."""

    AMOUNT = "amount"
    PERCENT = "percent"


class Basis(str, Enum):  # noqa: UP042
    """Declared by the caller or written in the text; never inferred from a value."""

    GROSS = "gross"
    NET = "net"
    UNSPECIFIED = "unspecified"


class Note(str):
    """What was assumed or left open, in words. It is text, with a ``code`` for programs: the codes
    stay as they are, while the words may change."""

    __slots__ = ("code",)
    code: str

    def __new__(cls, text: str, code: str = "other") -> Note:
        note = super().__new__(cls, text)
        object.__setattr__(note, "code", code)
        return note

    def __setattr__(self, name: str, value: object) -> None:
        raise AttributeError("a Note does not change: many amounts can have the same one")

    def __reduce__(self) -> tuple[type[Note], tuple[str, str]]:
        return type(self), (str(self), self.code)


# ---- errors --------------------------------------------------------------------------------


class AmountError(ValueError):
    """Every error this library raises on purpose. ``code`` says which one it is, by the name that
    the Rust and JavaScript packages have for it too."""

    code: str = ""


class ParseError(AmountError):
    """The text gave no single answer."""


class NotAnAmount(ParseError):
    """The text is not one amount."""

    code = "not_an_amount"


class AmbiguousAmount(ParseError):
    """The text has more than one sensible reading. ``readings`` says what they are."""

    code = "ambiguous"

    def __init__(self, message: str, readings: tuple[str, ...] = ()) -> None:
        super().__init__(message)
        self.readings = readings


class MismatchError(AmountError):
    """Two amounts that do not mean the same thing."""


class CurrencyMismatch(MismatchError):
    code = "currency_mismatch"


class BasisMismatch(MismatchError):
    code = "basis_mismatch"


class TypeMismatch(MismatchError, TypeError):
    code = "kind_mismatch"


class RangeNotSupported(AmountError):
    """A range has no single value, so it cannot be added or ordered."""

    code = "range_not_supported"


class UnspecifiedWarning(UserWarning):
    """Something left unstated was assumed to match. Strict mode raises instead."""


# ---- strictness ----------------------------------------------------------------------------

#: Read by the Rust core.
STRICT: ContextVar[bool] = ContextVar("amount_wrangler_strict", default=False)


@contextmanager
def strict_mode(on: bool = True) -> Iterator[None]:
    """Inside the block, combining stated with unstated raises instead of warning."""
    token = STRICT.set(on)
    try:
        yield
    finally:
        STRICT.reset(token)


# ---- what the functions return -------------------------------------------------------------


@dataclass(frozen=True, slots=True)
class Diagnostic:
    """What was read, or why nothing was."""

    text: str
    #: "ok", "assumed" (read, but see ``notes``), "unclear" or "refused".
    status: str
    amount: Amount | None = None
    reason: str = ""
    #: For "unclear": what it could mean.
    readings: tuple[str, ...] = ()
    notes: tuple[Note, ...] = ()

    def __str__(self) -> str:
        lines = [f"{self.text!r}: {self.status}"]
        if self.amount is not None:
            lines.append(f"  read as {self.amount}")
        if self.reason:
            lines.append(f"  {self.reason}")
        if self.readings:
            lines.append(f"  could be: {'; '.join(self.readings)}")
        lines += [f"  note: {note}" for note in self.notes]
        return "\n".join(lines)


@dataclass(frozen=True, slots=True)
class Found:
    """One amount in a text: ``text[start:end]`` is how it was written."""

    text: str
    start: int
    end: int
    #: What :func:`diagnose` says about it: the amount, or why it has none.
    reading: Diagnostic
    #: The word that makes it a limit, as in "over 5 crore". The amount is that limit.
    limit: str = ""

    @property
    def amount(self) -> Amount | None:
        return self.reading.amount


@dataclass(frozen=True, slots=True)
class Agreement:
    """The answer of :func:`agrees`. It counts as true if the amounts agree."""

    agrees: bool
    #: "exact" or "rounded" if they agree. If not, what differs: "value", "more digits",
    #: "currency", "basis", "kind", "range", or "too coarse" with ``max_error``.
    how: str
    #: How far the written amount is from the source, as a share of the source: 0.25 is 25% off.
    #: None if they cannot be compared, or if the source is zero and the written amount is not.
    error: Decimal | None = None
    notes: tuple[Note, ...] = ()

    def __bool__(self) -> bool:
        return self.agrees


@dataclass(frozen=True, slots=True)
class Checked:
    """One figure of a text, and whether a source has it."""

    #: The figure and its place, as :func:`find_amounts` gives it.
    found: Found
    #: "ok"; "assumed" (a source has it, but see ``notes``); "missing" (no source has it); or
    #: "unclear" (it cannot be read, or it is not said the way its source says it).
    status: str
    #: The places in ``sources`` of those that have it, the best one first.
    sources: tuple[int, ...] = ()
    #: What was assumed, or why it is missing or unclear.
    notes: tuple[Note, ...] = ()

    @property
    def supported(self) -> bool:
        """Whether a source has it: "ok" or "assumed"."""
        return self.status in ("ok", "assumed")


# ---- the classes of the core ---------------------------------------------------------------


@dataclass(frozen=True)
class _AmountFields:
    low: Decimal
    high: Decimal
    kind: Kind = Kind.AMOUNT
    currency: str | None = None
    currency_options: tuple[str, ...] = ()
    basis: Basis = Basis.UNSPECIFIED
    approximate: bool = False
    quantum: Decimal | None = field(default=None, compare=False)
    confidence: float = field(default=1.0, compare=False)
    notes: tuple[Note, ...] = field(default=(), compare=False)
    text: str = field(default="", compare=False)


@dataclass(frozen=True)
class _ScaleFields:
    multiplier: int
    currency: str | None = None
    currency_options: tuple[str, ...] = ()
    exceptions: tuple[str, ...] = ()
    text: str = field(default="", compare=False)


def as_dataclasses(amount: Any, scale: Any) -> None:
    """Tell ``dataclasses`` the fields of the core's classes, so that ``replace``, ``fields`` and
    ``asdict`` work on them."""
    for real, fields in ((amount, _AmountFields), (scale, _ScaleFields)):
        for name in ("__dataclass_fields__", "__dataclass_params__", "__match_args__"):
            setattr(real, name, getattr(fields, name))
