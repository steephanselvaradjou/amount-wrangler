"""A pandas column and its header, to exact values and a list of what was not read.

Needs pandas: ``pip install "amount-wrangler[pandas]"``.

A column of plain numbers has nowhere to say that one of them is in dollars. So ``values`` is
given only when every cell read means the same kind of thing; ``amounts`` is always there.
"""

from __future__ import annotations

from collections import Counter
from collections.abc import Sequence
from dataclasses import dataclass
from decimal import Decimal
from numbers import Integral
from typing import Any

import pandas as pd

from .header import detect_scale
from .parse import Diagnostic, diagnose
from .types import (
    _STRICT,
    AmbiguousAmount,
    Amount,
    Basis,
    BasisMismatch,
    CurrencyMismatch,
    Kind,
    MismatchError,
    Scale,
    TypeMismatch,
)
from .vocab import tidy

__all__ = ["read_column", "ColumnReading"]

#: What tables print where there is no figure. Not read as 0: some mean "none", some "not known".
_BLANK = {"", "-", "--", "(-)", "nil", "na", "n/a", "n.a.", "n.a", "nan", "none", "null"}


@dataclass(frozen=True, eq=False)
class ColumnReading:
    """What :func:`read_column` found. Everything keeps the index of the column."""

    #: One :class:`Amount` a cell, or None where nothing was read.
    amounts: pd.Series
    #: The cells to look at: ``cell``, ``status`` and ``reason``. The status is "unclear" or
    #: "refused" (not read), "range" (read, but not one value) or "assumed" (read, see reason).
    issues: pd.DataFrame
    #: What holds for the whole column.
    notes: tuple[str, ...]
    #: How many cells were empty, or a dash, or "nil".
    blank: int
    #: The scale the header stated.
    scale: Scale | None

    @property
    def unread(self) -> int:
        """How many cells hold something that was not read."""
        return int(self.issues["status"].isin(["unclear", "refused"]).sum())

    @property
    def values(self) -> pd.Series:
        """A column of ``Decimal``, None where there is no single value.

        Raises :class:`MismatchError` if the cells do not all mean the same kind of thing.
        """
        _shared(self.amounts)
        return self.amounts.map(
            lambda a: None if a is None or a.is_range else a.value
        ).astype(object).where(lambda s: s.notna(), None)

    @property
    def currency(self) -> str | None:
        """The currency of ``values``, or None if no cell and no header states exactly one."""
        return _shared(self.amounts)[0]

    def __str__(self) -> str:
        read = int(self.amounts.notna().sum())
        lines = [f"{read} read, {self.blank} blank, {self.unread} not read"]
        lines += [f"  note: {note}" for note in self.notes]
        for index, row in self.issues.head(10).iterrows():
            lines.append(f"  {index}: {row['cell']!r} {row['status']}: {row['reason']}")
        if len(self.issues) > 10:
            lines.append(f"  and {len(self.issues) - 10} more in .issues")
        return "\n".join(lines)


def read_column(
    column: pd.Series,
    header: str | Scale | None = None,
    *,
    labels: str | Sequence[Any] | pd.Series | pd.Index | None = None,
    basis: Basis | str | None = None,
    default_currency: str | None = None,
    decimal_mark: str | None = None,
    cr: str | None = None,
) -> ColumnReading:
    """Read every cell of ``column`` as an amount.

    ``header`` states the scale; without it, the column's own name is used. ``labels`` are the
    row names, for headers with exceptions such as "except per share data": a column of the same
    length, or one name for all. The other settings are those of :func:`parse_amount`.

    Cells that are already numbers are taken as written, a float by the shortest decimal that
    gives it, so 48213.6 is 48213.6. Raises :class:`AmbiguousAmount` if the header is unclear,
    or states another scale than the column's name does.
    """
    if not isinstance(column, pd.Series):
        raise TypeError(f"read_column reads one column (a Series), not {type(column).__name__}")
    names = _labels(labels, column)
    scale = _scale(header, column.name)
    settings: dict[str, Any] = {
        "scale": scale, "basis": basis, "default_currency": default_currency, "cr": cr,
    }
    # Wrong settings raise here, even when there is no cell to read.
    diagnose("0", decimal_mark=decimal_mark, **settings)

    found: list[Diagnostic | None] = []
    seen: dict[tuple[str, bool, str | None], Diagnostic] = {}
    blank: dict[str, bool] = {}
    # .array, because iterating a float32 column gives float64 and 0.1 becomes 0.10000000149.
    cells = list(column.array)
    for cell, name in zip(cells, names, strict=True):
        # Columns repeat themselves, so nothing is worked out twice for the same text.
        text: str | None
        if type(cell) is str:
            if cell not in blank:
                blank[cell] = _text(cell)[0] is None
            text, is_number = None if blank[cell] else cell, False
        else:
            text, is_number = _text(cell)
        if text is None:
            found.append(None)
            continue
        key = (text, is_number, name)
        if key not in seen:
            # In a number the dot is the decimal point, whatever the text around it uses.
            seen[key] = diagnose(
                text, label=name, decimal_mark="." if is_number else decimal_mark, **settings
            )
        found.append(seen[key])

    read = [d for d in found if d is not None and d.amount is not None]
    counts = Counter(note for d in read for note in dict.fromkeys(d.notes))
    common = [note for note, n in counts.items() if n == len(read)]
    notes = list(common)
    if scale is None:
        source = f"{column.name!r} states" if isinstance(column.name, str) else "nothing states"
        notes.insert(0, f"{source} no scale or currency: numbers are taken as written")
    printed = sum(d is None and isinstance(c, str) and bool(c.strip())
                  for c, d in zip(cells, found, strict=True))
    if printed:
        notes.append(f"left empty, not read as 0: a dash, 'nil' or the like in {_cells(printed)}")

    money = [d.amount for d in read if d.amount is not None and d.amount.kind is Kind.AMOUNT]
    unstated = sum(not (a.currency or a.currency_options) for a in money)
    if 0 < unstated < len(money):
        notes.append(f"no currency stated in {_cells(unstated)}, though the others state one")

    rows = []
    for i, d in enumerate(found):
        if d is None:
            continue
        reasons = [n for n in d.notes if n not in common]
        if d.amount is None:
            rows.append((i, d.status, d.reason))
        elif d.amount.is_range:
            rows.append((i, "range", "; ".join(["a range has no single value", *reasons])))
        elif reasons and d.amount.confidence < 1:
            rows.append((i, "assumed", "; ".join(reasons)))
    at = [i for i, *_ in rows]
    issues = pd.DataFrame(
        {
            "cell": pd.Series([cells[i] for i in at], dtype=object),
            "status": pd.Series([s for _, s, _ in rows], dtype=object),
            "reason": pd.Series([r for *_, r in rows], dtype=object),
        }
    )
    issues.index = column.index[at]
    amounts = pd.Series(
        [None if d is None else d.amount for d in found],
        index=column.index, name=column.name, dtype=object,
    )
    return ColumnReading(
        amounts, issues, tuple(notes), sum(d is None for d in found), scale
    )


def _scale(header: str | Scale | None, name: object) -> Scale | None:
    if header is None:
        return detect_scale(name) if isinstance(name, str) else None
    if isinstance(header, Scale):
        scale: Scale | None = header
    else:
        scale = detect_scale(header)
        if scale is None:
            raise AmbiguousAmount(f"the header {header!r} states no scale or currency")
    try:
        own = detect_scale(name) if isinstance(name, str) else None
    except AmbiguousAmount:
        own = None  # the header is there to settle it
    if own is not None and scale is not None and (
        own.multiplier != scale.multiplier or not _agree(own, scale)
    ):
        raise AmbiguousAmount(
            f"the column is named {name!r} but its header says {scale.text or scale!r}: "
            "rename it, or pass the header that is right for this column"
        )
    return scale


def _agree(a: Scale | Amount, b: Scale | Amount) -> bool:
    """False if the two state currencies that cannot be the same one."""
    one, two = _currencies(a), _currencies(b)
    return not one or not two or bool(set(one) & set(two))


def _currencies(a: Scale | Amount) -> tuple[str, ...]:
    return (a.currency,) if a.currency else a.currency_options


def _labels(labels: Any, column: pd.Series) -> list[str | None]:
    if labels is None or isinstance(labels, str):
        return [labels] * len(column)
    if isinstance(labels, pd.Series) and not labels.index.equals(column.index):
        raise ValueError("labels and the column have different indexes")
    names = [name if isinstance(name, str) else None for name in labels]
    if len(names) != len(column):
        raise ValueError(f"{len(names)} labels for {len(column)} cells")
    return names


def _text(cell: Any) -> tuple[str | None, bool]:
    """The cell as text, None if it is blank, and whether it was a number already."""
    if isinstance(cell, str):
        return (None if tidy(cell).lower() in _BLANK else cell), False
    if cell is None or (pd.api.types.is_scalar(cell) and pd.isna(cell)):
        return None, True
    if pd.api.types.is_bool(cell):
        return str(cell), False
    if isinstance(cell, Integral):
        return str(int(cell)), True
    if isinstance(cell, Decimal) or pd.api.types.is_float(cell):
        number = Decimal(str(cell))
        return (f"{number:f}" if number.is_finite() else str(cell)), True
    return str(cell), False


def _shared(amounts: pd.Series) -> tuple[str | None, tuple[str, ...]]:
    """The currency all cells share, or the mismatch, naming rows on each side of it."""
    read: list[tuple[Any, Amount]] = [(i, a) for i, a in amounts.items() if a is not None]
    percent = [i for i, a in read if a.kind is Kind.PERCENT]
    if percent and len(percent) < len(read):
        raise TypeMismatch(
            f"percentages (rows {_some(percent)}) among amounts: leave those rows out, "
            "or use .amounts"
        )
    first: tuple[str, ...] = ()
    where: Any = None
    unstated = []
    for i, a in read:
        options = _currencies(a)
        if not options:
            unstated.append(i)
            continue
        shared = tuple(c for c in first if c in options) if first else options
        if not shared:
            raise CurrencyMismatch(
                f"row {where!r} is in {'/'.join(first[:3])} and row {i!r} in "
                f"{'/'.join(options[:3])}: split the column by currency, or use .amounts"
            )
        if not first:
            where = i
        first = shared
    bases: dict[Basis, list[Any]] = {}
    for i, a in read:
        bases.setdefault(a.basis, []).append(i)
    if Basis.GROSS in bases and Basis.NET in bases:
        raise BasisMismatch(
            f"gross (rows {_some(bases[Basis.GROSS])}) and net (rows {_some(bases[Basis.NET])}) "
            "in one column: split it, or use .amounts"
        )
    if _STRICT.get():
        error: MismatchError | None = None
        if first and unstated:
            error = CurrencyMismatch(f"strict mode: no currency in rows {_some(unstated)}")
        elif len(bases) > 1:
            rows = _some(bases[Basis.UNSPECIFIED])
            error = BasisMismatch(f"strict mode: neither gross nor net in rows {rows}")
        if error is not None:
            raise error
    return (first[0], ()) if len(first) == 1 else (None, first)


def _cells(count: int) -> str:
    return f"{count} cell" if count == 1 else f"{count} cells"


def _some(rows: list[Any]) -> str:
    shown = ", ".join(repr(row) for row in rows[:3])
    return shown + (f" and {len(rows) - 3} more" if len(rows) > 3 else "")
