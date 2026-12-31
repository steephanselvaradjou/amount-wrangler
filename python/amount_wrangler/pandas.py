"""A pandas column and its header, to exact values and a list of what was not read.

Needs pandas: ``pip install "amount-wrangler[pandas]"``.

A column of plain numbers has nowhere to say that one of them is in dollars. So ``values`` is
given only when every cell read means the same kind of thing; ``amounts`` is always there.
"""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from decimal import Decimal
from numbers import Integral
from typing import Any

import pandas as pd

from . import _core
from ._api import settings
from ._core import Scale
from ._types import Basis, MismatchError, Note

__all__ = ["read_column", "ColumnReading"]


@dataclass(frozen=True, eq=False)
class ColumnReading:
    """What :func:`read_column` found. Everything keeps the index of the column."""

    #: One :class:`Amount` a cell, or None where nothing was read.
    amounts: pd.Series
    #: The cells to look at: ``cell``, ``status`` and ``reason``. The status is "unclear" or
    #: "refused" (not read), "range" (read, but not one value) or "assumed" (read, see reason).
    issues: pd.DataFrame
    #: What holds for the whole column.
    notes: tuple[Note, ...]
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
        shared = _shared(self.amounts)
        return shared[0] if len(shared) == 1 else None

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
    given = settings(header, None, basis, default_currency, decimal_mark, cr)
    # .array, because iterating a float32 column gives float64 and 0.1 becomes 0.10000000149.
    cells = list(column.array)
    name = column.name if isinstance(column.name, str) else None
    found, rows, notes, blank, scale = _core.read_column(
        name, [cell if type(cell) is str else _text(cell) for cell in cells], names, given
    )
    at = [i for i, *_ in rows]
    issues = pd.DataFrame(
        {
            "cell": pd.Series([cells[i] for i in at], dtype=object),
            "status": pd.Series([s for _, s, _ in rows], dtype=object),
            "reason": pd.Series([r for *_, r in rows], dtype=object),
        }
    )
    issues.index = column.index[at]
    amounts = pd.Series(found, index=column.index, name=column.name, dtype=object)
    return ColumnReading(amounts, issues, tuple(notes), blank, scale)


def _labels(labels: Any, column: pd.Series) -> list[str | None]:
    if labels is None or isinstance(labels, str):
        return [labels] * len(column)
    if isinstance(labels, pd.Series) and not labels.index.equals(column.index):
        raise ValueError("labels and the column have different indexes")
    names = [name if isinstance(name, str) else None for name in labels]
    if len(names) != len(column):
        raise ValueError(f"{len(names)} labels for {len(column)} cells")
    return names


def _text(cell: Any) -> str | tuple[str] | None:
    """The cell as text, a number as a tuple of its text, and None if there is nothing."""
    if isinstance(cell, str):
        return cell
    if cell is None or (pd.api.types.is_scalar(cell) and pd.isna(cell)):
        return None
    if pd.api.types.is_bool(cell):
        return str(cell)
    if isinstance(cell, Integral):
        return (str(int(cell)),)
    if isinstance(cell, Decimal) or pd.api.types.is_float(cell):
        number = Decimal(str(cell))
        return (f"{number:f}" if number.is_finite() else str(cell),)
    return str(cell)


def _shared(amounts: pd.Series) -> tuple[str, ...]:
    """The currencies all cells share. Raises if they do not mean the same kind of thing."""
    try:
        stated = [(i, a) for i, a in amounts.items() if a is not None]
        shared = _core.one_meaning([a for _, a in stated], [repr(i) for i, _ in stated])
        return tuple(shared)
    except MismatchError as exc:
        raise type(exc)(f"{exc}: split the column, or use .amounts") from None
