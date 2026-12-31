"""Every example in docs/behaviour-specification.md is true."""

import re
from pathlib import Path

import pytest

from amount_wrangler import diagnose

TEXT = (Path(__file__).parents[2] / "docs/behaviour-specification.md").read_text(encoding="utf-8")
TABLE = re.compile(r"^\| Written \| With \| Answer \|\n\|[-|]+\n((?:\|.*\n)+)", re.MULTILINE)
SETTINGS = {
    "header": "scale", "row": "label", "decimal mark": "decimal_mark", "cr": "cr",
    "default currency": "default_currency", "basis": "basis",
}


def examples():
    for table in TABLE.findall(TEXT):
        for line in table.splitlines():
            yield tuple(cell.strip() for cell in line.strip("|").split("|"))


@pytest.mark.parametrize("written, given, answer", list(examples()))
def test_the_example(written, given, answer):
    settings = dict(part.split(": ", 1) for part in given.split("; ") if part)
    read = diagnose(written.strip("`"), **{SETTINGS[k]: v for k, v in settings.items()})
    if answer in ("unclear", "refused"):
        assert read.status == answer
        return
    a = read.amount
    assert a is not None, read.reason
    said = [f"`{a.low}`"]
    if a.is_range:
        said += ["to", f"`{a.high}`"]
    said += [a.currency] if a.currency else ["open"] if a.currency_options else []
    said += [a.kind.value] if a.kind.value == "percent" else []
    said += [a.basis.value] if a.basis.value != "unspecified" else []
    said += ["approximate"] if a.approximate else []
    said += [f"`{note.code}`" for note in read.notes]
    assert " ".join(said) == answer


def test_there_are_examples():
    assert len(list(examples())) > 70
