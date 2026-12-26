"""Whether an amount that was written down is the amount it was taken from, perhaps rounded."""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass
from decimal import ROUND_HALF_EVEN, ROUND_HALF_UP, Context, Decimal

from .parse import parse_amount
from .types import Amount, Basis, _names, currencies, exact_add, in_strict_mode, narrow

__all__ = ["Agreement", "agrees", "find_agreeing"]

#: Rounding that moves a figure by more than this share of it gets a note.
_COARSE = Decimal("0.05")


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
    notes: tuple[str, ...] = ()

    def __bool__(self) -> bool:
        return self.agrees


def agrees(
    written: Amount | str, source: Amount | str, *, max_error: Decimal | str | None = None
) -> Agreement:
    """Whether ``written`` is ``source``, or ``source`` rounded to the digits that were written.

    ``₹1.34 billion`` agrees with ``₹134.31 Cr``. It works one way: a written amount with more
    digits than its source does not agree. Halves round away from zero. Every digit counts as
    written, so ``₹2,000`` agrees with ``₹1,999.60`` and not with ``₹1,960``.

    ``max_error``: how far off rounding may be, as a share: with ``"0.05"``, ``₹1 billion`` does
    not agree with ``₹134.31 Cr``. Without it, rounding by more than 5% gets a note.

    Text is read by :func:`parse_amount`, and raises what that raises.
    """
    limit = None
    if max_error is not None:
        if isinstance(max_error, (bool, float)):
            raise TypeError('max_error must be a Decimal or text such as "0.05"')
        limit = Decimal(max_error)
        if not limit.is_finite() or limit < 0:
            raise ValueError(f"max_error must be a number from 0, got {max_error!r}")
    return _compare(_read(written), _read(source), limit)


def find_agreeing(
    written: Amount | str, sources: Iterable[Amount | str], *,
    max_error: Decimal | str | None = None,
) -> list[tuple[int, Agreement]]:
    """The place in ``sources`` of each one that ``written`` agrees with, and how it does."""
    written = _read(written)
    answers = ((i, agrees(written, s, max_error=max_error)) for i, s in enumerate(sources))
    return [(i, answer) for i, answer in answers if answer]


def _read(amount: Amount | str) -> Amount:
    if isinstance(amount, Amount):
        return amount
    if isinstance(amount, str):
        return parse_amount(amount)
    raise TypeError(
        f"agrees compares amounts or their text, not {type(amount).__name__}: "
        "use Amount.of() for a number"
    )


def _compare(written: Amount, source: Amount, limit: Decimal | None) -> Agreement:
    if written.kind is not source.kind:
        return Agreement(False, "kind")
    if written.is_range is not source.is_range:
        return Agreement(False, "range")

    notes = []
    first, second = currencies(written), currencies(source)
    shared = narrow(first, second)
    if first and second and not shared:
        return Agreement(False, "currency")
    if set(first) != set(second):
        if in_strict_mode():
            return Agreement(False, "currency")
        if first and second:
            notes.append(f"{_names(max(first, second, key=len))} was taken as {_names(shared)}")
        else:
            missing = "written amount" if second else "source"
            notes.append(f"the {missing} has no currency; it was taken as {_names(shared)}")
    if written.basis is not source.basis:
        if in_strict_mode() or Basis.UNSPECIFIED not in (written.basis, source.basis):
            return Agreement(False, "basis")
        notes.append("only one of the two says gross or net")

    ends = [(written.low, source.low)]
    if written.is_range:
        ends.append((written.high, source.high))
    answers = [_end(w, s, _last(written, w), _last(source, s)) for w, s in ends]
    order = ("value", "more digits", "rounded", "exact")
    how = min((how for how, _ in answers), key=order.index)
    errors = [error for _, error in answers]
    known = [error for error in errors if error is not None]
    error = max(known) if len(known) == len(errors) else None
    if how == "rounded" and error is not None:
        if limit is not None and error > limit:
            return Agreement(False, "too coarse", error, tuple(notes))
        if limit is None and error > _COARSE:
            notes.append(f"rounding moved it by {error * 100:.0f}%")
    return Agreement(how in ("exact", "rounded"), how, error, tuple(notes))


def _last(amount: Amount, value: Decimal) -> int:
    """The power of ten of the last digit written."""
    if amount.quantum:
        return amount.quantum.adjusted()
    return min(int(value.as_tuple().exponent), 0)


def _end(
    written: Decimal, source: Decimal, last: int, source_last: int
) -> tuple[str, Decimal | None]:
    if written == source:
        return "exact", Decimal(0)
    error = None
    if source:
        gap = exact_add(written, source.copy_negate())
        error = Context(prec=6, rounding=ROUND_HALF_EVEN).divide(gap.copy_abs(), source.copy_abs())
    if last < source_last:
        return ("more digits" if _rounded(written, source_last) == source else "value"), error
    # "₹0 billion" is what every smaller amount rounds to, so it says nothing about this one.
    if written and _rounded(source, last) == written:
        return "rounded", error
    return "value", error


def _rounded(value: Decimal, last: int) -> Decimal:
    digits = max(value.adjusted() - last, 0) + 2
    return value.quantize(Decimal((0, (1,), last)), ROUND_HALF_UP, Context(prec=digits))
