"""Whether the figures in a text are the ones it was written from."""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass, replace
from decimal import Decimal

from .agree import Agreement, agrees
from .find import Found, find_amounts
from .parse import parse_amount
from .types import Amount, Basis, Scale, exact_add

__all__ = ["Checked", "check_text"]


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
    notes: tuple[str, ...] = ()

    @property
    def supported(self) -> bool:
        """Whether a source has it: "ok" or "assumed"."""
        return self.status in ("ok", "assumed")


def check_text(
    text: str, sources: Iterable[Amount | Found | str], *,
    scale: Scale | str | None = None, default_currency: str | None = None,
    decimal_mark: str | None = None, cr: str | None = None,
    max_error: Decimal | str | None = None,
) -> list[Checked]:
    """Every amount and percentage in ``text``, and whether one of ``sources`` has it.

    For a text that somebody, or a language model, wrote from data: a figure that no source has
    was made up, worked out, or copied wrongly. ``sources`` are amounts, their text, or what
    :func:`find_amounts` found in the text it was written from. A figure may round its source, as
    in :func:`agrees`, and ``max_error`` limits by how much.

    "Over €5 million" is unclear unless a source is exactly that, and so is a figure whose source
    has the other sign, as in "a loss of €5 million", or is gross where the figure is net. Plain
    numbers, such as "1,200 customers", are not checked.

    ``scale``, ``decimal_mark`` and ``cr`` are for ``text``, as in :func:`find_amounts`.
    ``default_currency`` is for sources given as text too, which raise if they cannot be read.
    """
    if isinstance(sources, (str, bytes)):
        raise TypeError("sources is a list of amounts: for a text, pass find_amounts(text)")
    known: list[tuple[int, Amount]] = []
    for i, source in enumerate(sources):
        amount = source.amount if isinstance(source, Found) else source
        if isinstance(amount, str):
            amount = parse_amount(amount, default_currency=default_currency)
        # What find_amounts could not read supports nothing.
        if amount is not None or not isinstance(source, Found):
            known.append((i, _checked_type(amount)))
    agrees("1", "1", max_error=max_error)  # a wrong setting raises, whether or not it is needed
    figures = find_amounts(
        text, scale=scale, default_currency=default_currency, decimal_mark=decimal_mark, cr=cr,
    )
    return [_check(found, known, max_error) for found in figures]


def _checked_type(source: object) -> Amount:
    if isinstance(source, Amount):
        return source
    raise TypeError(
        f"a source is an amount or its text, not {type(source).__name__}: "
        "use Amount.of() for a number"
    )


def _check(
    found: Found, known: list[tuple[int, Amount]], max_error: Decimal | str | None
) -> Checked:
    amount = found.amount
    if amount is None:
        return Checked(found, "unclear", notes=(found.reading.reason,))
    matches = _matches(amount, known, max_error)
    if found.limit:
        matches = [m for m in matches if m[1].how == "exact"]
        if not matches:
            note = f"{found.limit!r} makes this a limit, and no source is exactly {found.text!r}"
            return Checked(found, "unclear", notes=(note,))
    if matches:
        notes = tuple(dict.fromkeys((*found.reading.notes, *matches[0][1].notes)))
        places = tuple(i for i, _ in matches)
        return Checked(found, "assumed" if notes else "ok", places, notes)
    if amount.basis is not Basis.UNSPECIFIED:
        other = Basis.NET if amount.basis is Basis.GROSS else Basis.GROSS
        if _matches(replace(amount, basis=other), known, max_error):
            note = f"a source has this figure as {other.value}, not {amount.basis.value}"
            return Checked(found, "unclear", notes=(note,))
    if amount.is_range:
        ends = [
            _matches(replace(amount, low=end, high=end), known, max_error)
            for end in (amount.low, amount.high)
        ]
        if all(ends):
            notes = (*found.reading.notes, *ends[0][0][1].notes, *ends[1][0][1].notes)
            notes = tuple(dict.fromkeys((*notes, "the ends of the range are two sources")))
            return Checked(found, "assumed", (ends[0][0][0], ends[1][0][0]), notes)
    elif amount.value and _matches(-amount, known, max_error):
        return Checked(found, "unclear", notes=("a source has this figure with the other sign",))
    return Checked(found, "missing", notes=("no source has this figure",))


def _matches(
    amount: Amount, known: list[tuple[int, Amount]], max_error: Decimal | str | None
) -> list[tuple[int, Agreement]]:
    """The sources that ``amount`` agrees with, the closest first."""
    # Rounding moves an amount by half of its last digit at most, so the rest need no look.
    step = amount.quantum or Decimal(1)
    low, high = exact_add(amount.high, step.copy_negate()), exact_add(amount.high, step)
    answers = [
        (i, agrees(amount, source, max_error=max_error))
        for i, source in known if low <= source.high <= high
    ]
    found = [(i, answer) for i, answer in answers if answer]
    return sorted(found, key=lambda m: (len(m[1].notes), m[1].error or Decimal(0)))
