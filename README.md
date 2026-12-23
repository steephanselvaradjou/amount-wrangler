# amount-wrangler

Turns messy business amounts into exact values, and refuses to combine amounts that don't
mean the same thing.

```python
>>> from amount_wrangler import parse_amount, detect_scale
>>> parse_amount("₹5.2 Cr").value
Decimal('52000000')
>>> parse_amount("₹5.2 Cr") == parse_amount("₹52 million")
True
>>> detect_scale("Revenue (₹ in crore)").apply("48,213.60").value
Decimal('482136000000')

```

A figure read without its header is wrong by 1,000 or 10,000,000 times, and nothing about the
number looks wrong. This library reads the header, keeps every digit, and when a text has two
sensible readings it says so instead of picking one.

> **Status: beta.** The API may still change before 1.0; the
> [changelog](https://github.com/steephanselvaradjou/amount-wrangler/blob/main/CHANGELOG.md)
> will say when it does.

## Install

```bash
pip install amount-wrangler          # Python 3.10+, no dependencies
pip install "amount-wrangler[mcp]"   # with the MCP server for AI agents
pip install "amount-wrangler[pandas]"
```

## What it reads

| Written | Read as |
|---|---|
| `₹5.2 Cr`, `80 lakh`, `₹5L`, `₹1.5 lakh crore`, `1 crore 25 lakh` | Indian scales |
| `50k`, `$2.5M`, `USD 3.75 mn`, `€2.5bn`, `$2.5MM` | international scales |
| `1,00,000`, `100,000`, `€1.234,56`, `₹500/-` | either grouping; broken grouping is refused |
| `(1,200)`, `-₹1,200` | negatives |
| `50-60k`, `₹90 lakh to ₹1.2 crore` | a range: `.low` and `.high` |
| `~₹5 Cr`, `approx 5 Cr` | `.approximate` is true |
| `12.5%`, `25 bps` | a percentage, which never mixes with amounts |

`.value` is always a `Decimal`. `5.0 Cr` and `5 Cr` are equal, and `.quantum`, the size of the
last digit written, tells them apart.

## Crore and million

```python
>>> deal = parse_amount("₹5.2 Cr")
>>> deal.to("million"), deal.to("lakh")
(Decimal('52'), Decimal('520'))
>>> (deal + parse_amount("₹3.1 million")).value
Decimal('55100000')
>>> from amount_wrangler import format_amount
>>> format_amount(deal, style="international")
'₹52 million'
>>> format_amount(parse_amount("₹12,34,56,789"), digits=2)   # ~ because it was rounded
'~₹12.35 Cr'

```

## Tables: the scale is in the header

```python
>>> header = detect_scale("(₹ in crore, except per share data)")
>>> header
Scale(multiplier=10000000, currency='INR', currency_options=(), exceptions=('per share data',), text='(₹ in crore, except per share data)')
>>> header.apply("6,318.90", label="Profit after tax").value
Decimal('63189000000')
>>> header.apply("42.18", label="Earnings per share").value
Decimal('42.18')
>>> header.apply("21.4%", label="Tax rate").value
Decimal('21.4')

```

Pass the row's `label`: it is how "except per share data" is applied. Without it the cell is
scaled, with a note that it was not checked. A row called only `Diluted` is unclear: pass
the heading above it too, as in `Earnings per share: Diluted`. A cell with its own scale (`45 lakh` under
`₹ in crore`) keeps it. A cell in another currency than its header raises `CurrencyMismatch`.
A header whose unit is not understood raises; it is never taken as "no scale". So does a row
that is not an amount of money, such as `Debt equity ratio` or `Face value`, unless its cell is clear
without the header (`45%`).

## pandas columns

```python
import pandas as pd
from amount_wrangler.pandas import read_column

df = pd.DataFrame({
    "Item": ["Revenue", "Finance costs", "Tax", "Basic EPS", "Other income"],
    "FY2025": ["48,213.60", "(1,203.75)", "-", "42.18", "61,2.45"],
})
result = read_column(df["FY2025"], "(₹ in crore, except per share data)", labels=df["Item"])
print(result)
```

```text
3 read, 1 blank, 1 not read
  note: left empty, not read as 0: a dash, 'nil' or the like in 1 cell
  4: '61,2.45' refused: '61,2.45' has digits grouped neither the Indian way (1,00,000) nor the international way (100,000)
```

`result.values` is a column of `Decimal` with the same index, and `None` where nothing was read.
`result.issues` lists the cells that were not read, and those where something was assumed. A
dash is left empty, not read as 0.

Without a header, the column's own name is used, as in `df["Revenue (₹ in crore)"]`. If the name
and the header disagree, it raises. `values` raises too if the column mixes currencies, gross
with net, or percentages with amounts, because plain numbers would hide it; `result.amounts` still
has every cell.

## Amounts that don't mean the same thing

```python
>>> a = parse_amount("₹5.2 Cr", basis="net")
>>> b = parse_amount("80 lakh", basis="gross")
>>> a + b
Traceback (most recent call last):
amount_wrangler.types.BasisMismatch: cannot add net and gross amounts
>>> parse_amount("₹5 Cr") + parse_amount("$5 million")
Traceback (most recent call last):
amount_wrangler.types.CurrencyMismatch: cannot add INR and an open currency (USD, AUD, CAD, ...) amounts
>>> parse_amount("₹5 lakh") + parse_amount("12%")
Traceback (most recent call last):
amount_wrangler.types.TypeMismatch: cannot add a percentage and an amount

```

The same goes for `-`, `<`, `sum()` and `total()`. Gross and net are never guessed: pass
`basis=`, or have it written next to the amount (`₹5 Cr net`).

When only one side states its currency or basis, the other is assumed to match: the result
carries a note and a lower `confidence`, and Python shows an `UnspecifiedWarning`. In strict mode
it is an error:

```python
>>> from amount_wrangler import strict_mode, total
>>> with strict_mode():
...     a + parse_amount("₹80 lakh")
Traceback (most recent call last):
amount_wrangler.types.BasisMismatch: strict mode: one amount does not say gross or net; it was taken as net

```

`total(amounts, strict=True)` does the same for one sum. Ranges cannot be added or ordered in
this version.

## When it is not sure

```python
>>> from amount_wrangler import diagnose
>>> print(diagnose("5L"))
'5L': unclear
  'L' in '5L' is a scale or litres: write a currency or the full word
  could be: 500000; 5 litres
>>> print(diagnose("1,23,456.00 Cr"))
'1,23,456.00 Cr': unclear
  Cr in '1,23,456.00 Cr' is crore, or credit as bank statements write it: pass cr="crore" or cr="credit"
  could be: 1234560000000; 123456.00 credit

```

`parse_amount` raises `AmbiguousAmount` or `NotAnAmount` for these; `diagnose` returns the reason.

Each part is judged on its own. In `$100` the value is certain and the currency is not, so you
get the value, `currency=None`, the possible currencies in `currency_options`, and
`confidence` 0.5. `Rs` is the same: India, Pakistan, Nepal and Sri Lanka all use it.

| Setting | Settles |
|---|---|
| `default_currency="USD"` | `$100`, `Rs 100`, and numbers with no currency |
| `decimal_mark="."` or `","` | `1.234` and `12,50` |
| `cr="crore"` or `"credit"` | `1,23,456.00 Cr` |

| `confidence` | Means |
|---|---|
| 1.0 | everything was written |
| 0.8 | something was assumed; see `notes` |
| 0.5 | the currency is open |

## Command line and AI agents

```bash
amount-wrangler "₹5.2 Cr" --to million                       # 52
amount-wrangler "48,213.60" --header "(₹ in crore)" --json
amount-wrangler-mcp                                          # MCP server over stdio
```

The command exits with 1 if any amount was not read. The MCP server has one tool,
`parse_amount`, which takes the table header and row label as well as the text. To use it
without MCP, `amount_wrangler.tool.definition()` is the schema and `tool.call(arguments)` runs it.

## How well it works

| | Cases | Right | No answer | Wrong |
|---|---:|---:|---:|---:|
| **Public set** | | | | |
| amount-wrangler | 652 | 652 | 0 | 0 |
| quantulum3 0.12.0 | 487 | 233 | 24 | 230 |
| price-parser 0.5.1 | 487 | 133 | 4 | 350 |
| **Held-out set**, first run | | | | |
| amount-wrangler | 150 | 150 | 0 | 0 |
| quantulum3 0.12.0 | 113 | 52 | 5 | 56 |
| price-parser 0.5.1 | 113 | 14 | 1 | 98 |

The [benchmark](https://github.com/steephanselvaradjou/amount-wrangler/tree/main/benchmark) has
the cases, the rules behind the answers, and the script. "Wrong" is an answer that is not the
right one, given without saying so. The other two libraries were not made for Indian scales or
for refusing. They are scored on the value alone, and only on cases without a table header.

Two limits on what this shows. The public cases and the library have the same author. The
held-out cases were written from the rules by an author who saw neither, but both were AI
assisted, so they may share blind spots: later probing by hand still found header wordings that
neither set had covered. If you find a wrong answer, please
[report it](https://github.com/steephanselvaradjou/amount-wrangler/issues).

**Real reports found what those sets did not.** 28 published reports and 31 NSE filings, read after
0.1.0, gave 80 more cases, chosen because their headers and rows vary or are awkward. Version 0.1.0
got 13 of them wrong. They are fixed and now part of the tests, which says nothing about the next
unusual header: check the ones you use with `diagnose`. No US filings were in that check.

**It is not a claim about AI models.** In a small test before this library was written, Claude
Sonnet answered 58 of 60 such questions as expected, and the other two are open to debate. The
use here is checking and loading data in code, where the same input has to give the same answer
every time.

## What it leaves out

Physical units ([pint](https://github.com/hgrecco/pint) has those), currency conversion, guessing
gross or net, dates and fiscal years
([date-wrangler](https://github.com/steephanselvaradjou/date-wrangler)), finding amounts inside
longer text, number words ("five crore"), and digits other than 0-9.

## License

MIT
