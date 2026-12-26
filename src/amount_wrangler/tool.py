"""One tool for AI agents: a definition to send and a function to call.

The header is an argument because an agent reading a table knows it, and a number without its
header is how a figure ends up 1000 times too small.
"""

from __future__ import annotations

import copy
from typing import Any

from .format import format_amount
from .parse import diagnose
from .vocab import CODES

__all__ = ["NAME", "ToolInputError", "definition", "call"]

NAME = "parse_amount"

_PROPERTIES: dict[str, dict[str, Any]] = {
    "text": {
        "type": "string",
        "description": "One amount exactly as written: '$2.5M', '48,213.60', '(1,200)', "
        "'50-60k'.",
    },
    "header": {
        "type": "string",
        "description": "For a table cell: the table's title, column header or note that states "
        "units, copied whole, e.g. '(US$ in millions, except per share data)'.",
    },
    "label": {
        "type": "string",
        "description": "For a table cell: the row's name, e.g. 'Diluted EPS'.",
    },
    "basis": {
        "type": "string", "enum": ["gross", "net"],
        "description": "Only when the source says so. Never guess it.",
    },
    "default_currency": {
        "type": "string",
        "description": "ISO code to use for a bare number, or for $, ¥ or Rs, when it is known.",
    },
    "decimal_mark": {
        "type": "string", "enum": [".", ","],
        "description": "Only when the source shows which it uses: settles '1.234' and '12,50'.",
    },
    "cr": {
        "type": "string", "enum": ["crore", "credit"],
        "description": "Only when the source shows it: what 'Cr' after a number means.",
    },
}
_DESCRIPTION = (
    "Turn one written business amount into its exact full value. Reads thousand, million, "
    "billion, lakh, crore, bps, brackets for negatives, ranges, and the scale stated in a table "
    "header. "
    "Returns status 'ok' or 'assumed' with the value (check 'notes'), or 'unclear' or 'refused' "
    "with a reason: then ask the user or look for context, and do not guess a value."
)
_TEXT = {"type": "string"}
OUTPUT_SCHEMA: dict[str, Any] = {
    "type": "object",
    "properties": {
        "status": {"type": "string", "enum": ["ok", "assumed", "unclear", "refused"]},
        "kind": {"type": "string", "enum": ["amount", "percent"]},
        "value": {**_TEXT, "description": "Exact decimal, in full. Absent for a range."},
        "low": _TEXT, "high": _TEXT,
        "currency": {"type": ["string", "null"]},
        "currency_options": {"type": "array", "items": _TEXT},
        "basis": {"type": "string", "enum": ["gross", "net", "unspecified"]},
        "approximate": {"type": "boolean"},
        "indian": {**_TEXT, "description": "The amount in lakh and crore."},
        "international": {**_TEXT, "description": "The amount in million and billion."},
        "notes": {"type": "array", "items": _TEXT},
        "reason": _TEXT,
        "readings": {"type": "array", "items": _TEXT},
    },
    "required": ["status"],
}


class ToolInputError(ValueError):
    """The call was malformed; the message says how to fix it."""


def definition() -> dict[str, Any]:
    """The tool, as the Anthropic API takes it. The parameters are plain JSON Schema."""
    return {
        "name": NAME,
        "description": _DESCRIPTION,
        "input_schema": {
            "type": "object", "properties": copy.deepcopy(_PROPERTIES), "required": ["text"],
            "additionalProperties": False,
        },
    }


def call(arguments: dict[str, Any]) -> dict[str, Any]:
    """Run the tool. Values come back as strings, because JSON numbers lose digits."""
    unknown = sorted(set(arguments) - set(_PROPERTIES))
    if unknown:
        raise ToolInputError(f"unknown argument {unknown[0]!r}; use {', '.join(_PROPERTIES)}")
    given = {k: v for k, v in arguments.items() if v is not None}
    if "text" not in given:
        raise ToolInputError("'text' is required")
    for key, value in given.items():
        if not isinstance(value, str):
            raise ToolInputError(f"{key!r} must be a string, as written in the source")
    for key in ("basis", "decimal_mark", "cr"):
        allowed = _PROPERTIES[key]["enum"]
        if key in given and given[key] not in allowed:
            raise ToolInputError(f"{key!r} must be {allowed[0]!r} or {allowed[1]!r}")
    currency = given.get("default_currency")
    if currency is not None and currency.upper() not in CODES:
        raise ToolInputError(f"unknown currency code {currency!r}")

    found = diagnose(
        given["text"], scale=given.get("header"), label=given.get("label"),
        basis=given.get("basis"), default_currency=currency,
        decimal_mark=given.get("decimal_mark"), cr=given.get("cr"),
    )
    amount = found.amount
    if amount is None:
        answer: dict[str, Any] = {"status": found.status, "reason": found.reason}
        if found.readings:
            answer["readings"] = list(found.readings)
        return answer
    answer = {"status": found.status, "kind": amount.kind.value}
    if amount.is_range:
        answer.update(low=f"{amount.low:f}", high=f"{amount.high:f}")
    else:
        answer["value"] = f"{amount.value:f}"
    if amount.kind.value == "amount":
        answer["currency"] = amount.currency
        if amount.currency_options:
            answer["currency_options"] = list(amount.currency_options)
        answer.update(
            basis=amount.basis.value,
            indian=format_amount(amount, "indian"),
            international=format_amount(amount, "international"),
        )
    answer["approximate"] = amount.approximate
    if found.notes:
        answer["notes"] = list(found.notes)
    return answer
