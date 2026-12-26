# amount-wrangler

Turns messy business amounts into exact values, and refuses to combine amounts that don't
mean the same thing.

```python
>>> from amount_wrangler import parse_amount, detect_scale
>>> parse_amount("US$2.5bn").value
Decimal('2500000000')
>>> parse_amount("€1.234,56").value
Decimal('1234.56')
>>> detect_scale("(US$ in millions)").apply("391,035").value
Decimal('391035000000')

```

A figure read without its header is wrong by a thousand or a million times, and nothing about the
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
| `50k`, `$2.5M`, `USD 3.75 mn`, `€2.5bn`, `3,4 Mrd. €`, `£1.2tn` | thousands to trillions |
| `1,234,567.89`, `€1.234,56`, `1 234,56 €`, `CHF 1'234.50` | either decimal mark; broken grouping is refused |
| `(1,200)`, `-$1,200` | negatives |
| `50-60k`, `$900k to $1.2 million` | a range: `.low` and `.high` |
| `~$5M`, `approx 5 million` | `.approximate` is true |
| `12.5%`, `25 bps` | a percentage, which never mixes with amounts |
| `₹5.2 crore`, `80 lakh`, `1,00,000` | South Asian scales and grouping |

Currencies are read from their symbols (`$`, `€`, `£`, `¥`, `₹`, `₩`, `₦`, `₱`, `₺` and others), marks such
as `US$`, `A$`, `R$`, `kr` and `RM`, and ISO codes (`CHF 1,200`, `5 million AED`).

`.value` is always a `Decimal`. `$5.0M` and `$5M` are equal, and `.quantum`, the size of the
last digit written, tells them apart.

## Changing the scale

```python
>>> deal = parse_amount("€1,250 million")
>>> deal.to("billion"), deal.to("thousand")
(Decimal('1.25'), Decimal('1250000'))
>>> (deal + parse_amount("€50k")).value
Decimal('1250050000')
>>> from amount_wrangler import format_amount
>>> format_amount(deal)
'€1.25 billion'
>>> format_amount(parse_amount("US$123,456,789"), digits=2)   # ~ because it was rounded
'~US$123.46 million'

```

`to` takes any scale the library reads. `format_amount` writes rupees in lakh and crore unless
you pass `style="international"`.

## Tables: the scale is in the header

```python
>>> header = detect_scale("(US$ in millions, except per share data)")
>>> header
Scale(multiplier=1000000, currency='USD', currency_options=(), exceptions=('per share data',), text='(US$ in millions, except per share data)')
>>> header.apply("93,736", label="Net income").value
Decimal('93736000000')
>>> header.apply("6.11", label="Earnings per share").value
Decimal('6.11')
>>> header.apply("24.1%", label="Tax rate").value
Decimal('24.1')

```

Pass the row's `label`: it is how "except per share data" is applied. Without it the cell is
scaled, with a note that it was not checked. A row called only `Diluted` is unclear: pass
the heading above it too, as in `Earnings per share: Diluted`. A cell with its own scale (`$45k` under
`$ in millions`) keeps it. A cell in another currency than its header raises `CurrencyMismatch`.

These raise instead of guessing, unless the cell is clear without its header, as `45%` is:

- a unit that is misspelt or differs by language: `₹ Millon`, `$ mil`;
- a row that is not an amount of money: `Employees`, `Revenue growth`, `Debtor days`;
- a header passed to `parse_amount` that states no scale or currency, such as `Revenue`;
- `1.234` or `1,234` under `Mio. €`, `Mrd. €` or `TEUR`, where the comma may be the decimal mark.

A row whose name does not show that it is money, such as `Bluebirds`, is scaled, with a note and a
lower `confidence`.

## pandas columns

```python
import pandas as pd
from amount_wrangler.pandas import read_column

df = pd.DataFrame({
    "Item": ["Revenue", "Finance costs", "Tax", "Basic EPS", "Other income"],
    "FY2025": ["48,213.6", "(1,203.7)", "-", "6.11", "61,2.4"],
})
result = read_column(df["FY2025"], "(US$ in millions, except per share data)", labels=df["Item"])
print(result)
```

```text
3 read, 1 blank, 1 not read
  note: left empty, not read as 0: a dash, 'nil' or the like in 1 cell
  4: '61,2.4' refused: '61,2.4' has commas in the wrong places for 1,234,567 or 12,34,567
```

`result.values` is a column of `Decimal` with the same index, and `None` where nothing was read.
`result.issues` lists the cells that were not read, and those where something was assumed. A
dash is left empty, not read as 0. What holds for many rows is in `result.notes`.

Without a header, the column's own name is used, as in `df["Revenue ($ in millions)"]`. If the name
and the header disagree, it raises. `values` raises too if the column mixes currencies, gross
with net, or percentages with amounts, because plain numbers would hide it; `result.amounts` still
has every cell.

## Amounts that don't mean the same thing

```python
>>> a = parse_amount("€5.2 million", basis="net")
>>> b = parse_amount("€800k", basis="gross")
>>> a + b
Traceback (most recent call last):
amount_wrangler.types.BasisMismatch: cannot add net and gross amounts
>>> parse_amount("€5 million") + parse_amount("£5 million")
Traceback (most recent call last):
amount_wrangler.types.CurrencyMismatch: cannot add EUR and GBP amounts
>>> parse_amount("€5 million") + parse_amount("12%")
Traceback (most recent call last):
amount_wrangler.types.TypeMismatch: cannot add a percentage and an amount

```

The same goes for `-`, `<`, `sum()` and `total()`. Gross and net are never guessed: pass
`basis=`, or have it written next to the amount (`€5 million net`).

When only one side states its currency or basis, the other is assumed to match: the result
carries a note and a lower `confidence`, and Python shows an `UnspecifiedWarning`. In strict mode
it is an error:

```python
>>> from amount_wrangler import strict_mode, total
>>> with strict_mode():
...     a + parse_amount("€800k")
Traceback (most recent call last):
amount_wrangler.types.BasisMismatch: strict mode: one amount does not say gross or net; it was taken as net

```

`total(amounts, strict=True)` does the same for one sum. Ranges cannot be added or ordered in
this version.

## When it is not sure

```python
>>> from amount_wrangler import diagnose
>>> print(diagnose("5m"))
'5m': unclear
  'm' in '5m' is a scale or metres: write a currency or the full word
  could be: 5000000; 5 metres
>>> print(diagnose("€1.234"))
'€1.234': unclear
  '1.234' is a decimal in English and 1234 where a dot groups thousands: pass decimal_mark="." or ","
  could be: 1.234; 1234

```

`parse_amount` raises `AmbiguousAmount` or `NotAnAmount` for these; `diagnose` returns the reason.

Each part is judged on its own. In `$100` the value is certain and the currency is not, so you
get the value, `currency=None`, the possible currencies in `currency_options`, and
`confidence` 0.5. `¥` (yen or yuan) and `Rs` are the same.

| Setting | Settles |
|---|---|
| `default_currency="USD"` | `$100`, `¥100`, and numbers with no currency |
| `decimal_mark="."` or `","` | `1.234`, `12,50` and `12 500` |
| `cr="crore"` or `"credit"` | `Cr` after a number, where it could be either |

The command line and the MCP tool take the same settings.

| `confidence` | Means |
|---|---|
| 1.0 | everything was written |
| 0.8 | something was assumed; see `notes` |
| 0.5 | the currency is open |

## Command line and AI agents

```bash
amount-wrangler "€1.25 billion" --to million                 # 1250
amount-wrangler "391,035" --header "(US$ in millions)" --json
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
right one, given without saying so. The other two libraries were not made for refusing. They
are scored on the value alone, and only on cases without a table header.

About half the cases use lakh, crore, rupees or South Asian grouping, which is hard on the other
two. Without those (`run.py --no-south-asian`), on the public set: amount-wrangler 332 of 332
right, quantulum3 146 of 258, price-parser 77 of 258.

Two limits on what this shows. The public cases and the library have the same author. The
held-out cases were written from the rules by an author who saw neither, but both were AI
assisted, so they may share blind spots: later probing by hand still found header wordings that
neither set had covered. If you find a wrong answer, please
[report it](https://github.com/steephanselvaradjou/amount-wrangler/issues).

**Real reports found what those sets did not.** 28 published reports from Asia, Europe and
Australia and 31 stock exchange filings, read after 0.1.0, gave 80 more cases, chosen because their
headers and rows vary or are awkward. Version 0.1.0 got 13 of them wrong. They are fixed and now
part of the tests, which says nothing about the next unusual header: check the ones you use with
`diagnose`. Most were from Asia, and none from the US.

**A review of the code after that found more**, and most of them were wrong without saying so: a scale
lost after "excluding tax", misspelt units taken as no scale, rows such as `Employees` scaled as
money. The 80 cases in `review.jsonl` came from it, and all are read correctly now.

**It is not a claim about AI models.** In a small test before this library was written, Claude
Sonnet answered 58 of 60 such questions as expected, and the other two are open to debate. The
use here is checking and loading data in code, where the same input has to give the same answer
every time.

## What it leaves out

Physical units ([pint](https://github.com/hgrecco/pint) has those), currency conversion, guessing
gross or net, dates and fiscal years
([date-wrangler](https://github.com/steephanselvaradjou/date-wrangler)), finding amounts inside
longer text, number words ("five million"), and digits other than 0-9.

**Not read yet:** Chinese and Japanese scales (`5億`), short forms that differ by language (`R$ 5 mi`),
and a minus sign after the number (`1,200-`). These are refused, not guessed.

## License

MIT
