# amount-wrangler

[![CI](https://github.com/steephanselvaradjou/amount-wrangler/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/steephanselvaradjou/amount-wrangler/actions/workflows/ci.yml)
[![Coverage](https://codecov.io/gh/steephanselvaradjou/amount-wrangler/branch/main/graph/badge.svg)](https://codecov.io/gh/steephanselvaradjou/amount-wrangler)
[![PyPI](https://img.shields.io/pypi/v/amount-wrangler)](https://pypi.org/project/amount-wrangler/)
[![Python](https://img.shields.io/pypi/pyversions/amount-wrangler)](https://pypi.org/project/amount-wrangler/)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](https://github.com/steephanselvaradjou/amount-wrangler/blob/main/LICENSE)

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

<!-- No version of this library anywhere in this file, on purpose: PyPI shows the released one
     above it, and a copy here would go stale. python/tests/test_packaging.py checks this. -->
> **Status: beta.** The API may still change before 1.0.
> [What counts as a breaking change](https://github.com/steephanselvaradjou/amount-wrangler#what-counts-as-a-breaking-change) says how, and what that
> means for the answers themselves.

## Why another amount library

Most parsers answer "what number is this?". amount-wrangler answers **"how much money is this, and
can I add it to that?"**

In a report, `391,035` can mean 391 billion dollars, because the scale is in the table header. So the
header is part of the reading, and so are the currency and whether the amount is gross or net. If a
text has two sensible readings, you get a reason and what it could mean, not a guess.
[How amounts are read](https://github.com/steephanselvaradjou/amount-wrangler/blob/main/docs/behaviour-specification.md)
has every rule with examples.

**Check it yourself.** On 150 cases written by an author who had seen neither the parser nor its other
tests, the first run got all 150 right. Then 80 awkward cases from published reports found 13
mistakes, and a review of the code found more, such as a scale lost after "excluding tax". Those are
fixed, and every one is now a test. The [benchmark](https://github.com/steephanselvaradjou/amount-wrangler/tree/main/benchmarks) lists every case, and
[How well it works](https://github.com/steephanselvaradjou/amount-wrangler#how-well-it-works) says what this does not show.

It still does not read Chinese and Japanese scales (`5億`), the scale words of Eastern Europe outside
Poland, or a minus sign after the number. It refuses those. It cannot always tell that a row is not
money: a name it does not know is scaled, with a note.

## Install

```bash
pip install amount-wrangler          # Python 3.11+, no dependencies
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
| `TEUR 478`, `Mio. EUR 5`, `5 MSEK` | a unit before the number, or joined to the currency |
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
you pass `style="international"`. Halves round away from zero.

For a column, choose one unit and use it in every cell:

```python
>>> from amount_wrangler import Amount, choose_unit
>>> column = [Amount.of(n, "USD") for n in (250_000, 1_200_000, 35_000_000)]
>>> unit = choose_unit(column)
>>> [format_amount(a, unit=unit, digits=2, rounded_mark=False) for a in column]
['US$0.25 M', 'US$1.20 M', 'US$35.00 M']
>>> from amount_wrangler import format_header
>>> format_header(unit, "USD")
'(US$ M)'
>>> [format_amount(a, unit=unit, digits=2, symbol=False, unit_name=False) for a in column]
['0.25', '1.20', '35.00']

```

The second list is for a column under that header, which `detect_scale` reads back. An amount that would be
cut to zero keeps two digits: 4,000 dollars is `US$0.004 M`, never `US$0.00 M`.

`symbol="$"` changes the mark, `symbol=False` and `unit_name=False` leave a bare number for a column whose
header says the rest, and `step_down=True` writes very small amounts in a smaller unit. The
[shared cases](https://github.com/steephanselvaradjou/amount-wrangler/tree/main/tests/fixtures) are plain JSON, for code in another language that has to write the
same text.

## Amounts inside a text

```python
>>> from amount_wrangler import find_amounts
>>> text = "Sales rose 12.5% to €1.25 billion, with over $5m from Asia. We paid 5m."
>>> for found in find_amounts(text):
...     print(found.start, repr(found.text), found.reading.status, found.limit)
11 '12.5%' ok 
20 '€1.25 billion' ok 
45 '$5m' assumed over
68 '5m' unclear 

```

Each one has its place in the text and what `diagnose` says about it. Plain numbers, dates and codes are
left out. What cannot be read, such as `$5 mil` or `five million`, is reported and not dropped, and so is a
word that changes the meaning: `over`, `about`, `net`, `per share`.

A report often states its unit once and then writes `$510` for 510 million. Pass that unit as `scale`:

```python
>>> text = "Cash was $510, up from $381 and $402 million. The dividend was $2.75 per share."
>>> for found in find_amounts(text, scale="(US$ in millions)"):
...     print(found.text, "=", found.amount.value)
$510 = 510000000
$381 = 381000000
$402 million = 402000000
$2.75 = 2.75

```

Each amount that takes the unit has a note, since `$25` in such a text can still be 25 dollars. What is
about one share, has cents or is written out in full stays as it is, and what may be either is unclear.
Without `scale`, `$510` is 510 dollars, with a note if the text itself says "in millions".

## Does a figure match its source?

```python
>>> from amount_wrangler import agrees
>>> agrees("US$1.34 billion", "US$1,343.1 million").how
'rounded'
>>> agrees("US$1.43 billion", "US$1,343.1 million").how
'value'
>>> agrees("US$1 billion", "US$1,343.1 million").notes
('rounding moved it by 26%',)

```

The written figure may round its source, and not the other way round. `max_error="0.05"` refuses coarse
rounding. `find_agreeing(figure, sources)` checks one figure against many.

`check_text` does it for a whole text, such as a summary that a language model wrote from your data:

```python
>>> from amount_wrangler import check_text
>>> data = ["US$1,343.1 million", "12.5%", "-US$20 million"]
>>> summary = "Sales rose 12.5% to US$1.34 billion, and costs fell 8.1%. The loss was US$20 million."
>>> for figure in check_text(summary, data):
...     print(figure.found.text, figure.status, *figure.notes, sep=" | ")
12.5% | ok
US$1.34 billion | ok
8.1% | missing | no source has this figure
US$20 million | unclear | a source has this figure with the other sign

```

`missing` means that no source has the figure: it was made up, worked out or copied wrongly. It does not check that
the words around a figure are true, or plain numbers such as `1,200 customers`. The sources can also be a
text: `check_text(summary, find_amounts(report))`.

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

- a unit that is misspelt, or in a form that is not read: `$ Millon`, `$ mil`, `tis. Kč`;
- `(100 million yen)`, which is a unit or an amount. `in 100 million yen` is read as the unit;
- a row that is not an amount of money: `Employees`, `Revenue growth`, `Debtor days`;
- a header passed to `parse_amount` that states no scale or currency, such as `Revenue`;
- `1.234` or `1,234` under `Mio. €`, `TEUR`, `en millions d'euros` and the like, where the comma may be the
  decimal mark.

A row whose name does not show that it is money, such as `Bluebirds` or `Total stores`, is scaled, with a note and a
lower `confidence`.

### Headers in other languages

```python
>>> detect_scale("(en milliers d'euros)").multiplier
1000
>>> detect_scale("Mkr").multiplier
1000000
>>> parse_amount("12,5", scale="(milioni di euro)").value
Decimal('12500000')

```

Headers are read in French, German, Italian, Spanish, Portuguese, Polish, Dutch, Swedish, Norwegian, Danish and
Finnish. In these, `1,234` may be 1.234, so pass `decimal_mark` for the column. Rows named for a figure
per share, a number of shares, a rate or staff are known in these languages. Most other row names
are not, and get the note.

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
and the header disagree, it raises, and so it does if the name is not one of money, such as `Shares outstanding` or `FY24 %`.
A name that is not known gets a note. `values` raises too if the column mixes currencies, gross
with net, or percentages with amounts, because plain numbers would hide it; `result.amounts` still
has every cell.

## Amounts that don't mean the same thing

```python
>>> a = parse_amount("€5.2 million", basis="net")
>>> b = parse_amount("€800k", basis="gross")
>>> a + b
Traceback (most recent call last):
amount_wrangler.BasisMismatch: cannot add net and gross amounts
>>> parse_amount("€5 million") + parse_amount("£5 million")
Traceback (most recent call last):
amount_wrangler.CurrencyMismatch: cannot add EUR and GBP amounts
>>> parse_amount("€5 million") + parse_amount("12%")
Traceback (most recent call last):
amount_wrangler.TypeMismatch: cannot add a percentage and an amount

```

The same goes for `-`, `<`, `sum()` and `total()`, which is the faster one for thousands of amounts. Gross and net are never guessed: pass
`basis=`, or have it written next to the amount (`€5 million net`).

When only one side states its currency or basis, the other is assumed to match: the result
carries a note and a lower `confidence`, and Python shows an `UnspecifiedWarning`. In strict mode
it is an error:

```python
>>> from amount_wrangler import strict_mode, total
>>> with strict_mode():
...     a + parse_amount("€800k")
Traceback (most recent call last):
amount_wrangler.BasisMismatch: strict mode: one amount does not say gross or net; it was taken as net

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

A note is text with a `code` for programs, and an error has one too. The codes stay as they are, while the
words may change:

```python
>>> parse_amount("$5 million").notes[0].code
'open_currency'

```

## Command line and AI agents

```bash
amount-wrangler "€1.25 billion" --to million                 # 1250
amount-wrangler "391,035" --header "(US$ in millions)" --json
amount-wrangler-mcp                                          # MCP server over stdio
```

The command exits with 1 if any amount was not read. The MCP server has three tools:

- `parse_amount` reads one amount, and takes the table header and row label as well.
- `find_amounts` finds the amounts in a text.
- `check_text` says which figures of a text its sources do not have.

To use them without MCP, `amount_wrangler.tool.definitions()` gives their schemas and
`tool.run(name, arguments)` runs one.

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

The [benchmark](https://github.com/steephanselvaradjou/amount-wrangler/tree/main/benchmarks) has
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
[report it](https://github.com/steephanselvaradjou/amount-wrangler/issues/new?template=wrong_reading.yml):
it becomes a permanent test.

**Real reports found what those sets did not.** 28 published reports from Asia, Europe and
Australia and 31 stock exchange filings, read after the first release, gave 80 more cases, chosen
because their headers and rows vary or are awkward. The first release got 13 of them wrong. Most
were from Asia.

**US annual reports carry their own answers**, because companies tag each number with its scale and
value. The rules were corrected on 38 reports (10-K), then run on 33 others. Of 43,474 amounts of money
under a header, 98.0% were right, 1.7% were refused, 0.2% were wrong with a note, and 14 were wrong
without one. Give each column its own header: a column of percentages under "in millions" looks like
money.

**Reports from 39 European companies** were used the same way: 20 to write the rules for their languages, 19 to
test them. Of 2,819 amounts of money under a header, 97.6% were right, 2.3% were refused and 1 was wrong.
The release before refused half of them.

**Reports in German** came later: 5 to write the rules, then 31 from Austria that the rules had not seen. Of
the 7,725 amounts of money in the tables of 26 that have a text with a unit near them, 7,223 were right, 476 were
refused and 26 were wrong. Most of the refused and wrong ones had a footnote taken for the header, or digits
that the PDF had split. For sentences, such as `TEUR 9.088 (2024: TEUR 8.473)`, the last 7 of the 31 were
kept back until the code was finished: of 2,769 amounts, 2,753 were right and 16 were refused. The release
before did not find 886 of them.

**The sentences of 40 of the US reports** tested `find_amounts` before its rules had seen them. Of 6,019 tagged
amounts whose unit is in the sentence, 6,013 were right. One was misread, two were not found, and three
had a tag that does not fit the text. Amounts like `$510`, whose unit is said elsewhere, were tested in the
same way with `scale`: of 773, 763 were right, 5 were unclear and 5 were wrong with a note. Of 400 amounts
in plain dollars in the same texts, 16 were taken to be in the unit, with a note.

**A review of the code after that found more**, and most of them were wrong without saying so: a scale
lost after "excluding tax", misspelt units taken as no scale, rows such as `Employees` scaled as
money. A second look found more of the same kinds, such as `Debt/Equity`.
The 128 cases in `review.jsonl` came from both.

All of these are fixed and now part of the tests, which says nothing about the next unusual header:
check the ones you use with `diagnose`.

**It is not a claim about AI models.** In a small test before this library was written, Claude
Sonnet answered 58 of 60 such questions as expected, and the other two are open to debate. The
use here is checking and loading data in code, where the same input has to give the same answer
every time.

## What it leaves out

Physical units ([pint](https://github.com/hgrecco/pint) has those), currency conversion, guessing
gross or net, dates and fiscal years
([date-wrangler](https://github.com/steephanselvaradjou/date-wrangler)), number words ("five
million"), and digits other than 0-9.

**Not read yet:** Chinese and Japanese scales (`5億`), Czech, Hungarian, Romanian, Greek and Russian
ones (`tis. Kč`), short forms that differ by language (`R$ 5 mi`), words for 10^12 that others use for
10^9 (`billones`), and a minus sign after the number (`1,200-`). These are refused, not guessed.

## What counts as a breaking change

A parser can break you in two ways: by changing its API, or by changing its answers. The second
matters more here. A header read another way can move a figure ten million times, while your code
still runs.

| Change | Released as |
|---|---|
| A public name removed or renamed, a signature or return type changed, a setting removed | a new **major** version, or a **minor** one before 1.0 |
| An amount or header that was misread is now read correctly, or refused | a **patch** or **minor** version, marked *Changes answers* |
| A deliberate new reading under the default settings | a **minor** version, marked *Changes answers*, with the old reading and how to keep it |
| A text that was refused is now read | a **minor** version |
| Speed, error messages, documentation | any version |

No answer changes silently. Before every release, every text, header and row name in the benchmark
and the tests is read under several settings and compared with the previous release
(`scripts/compare.py`). Each difference is reviewed, and each one that ships is listed under
**Changes answers** in the [changelog](https://github.com/steephanselvaradjou/amount-wrangler/blob/main/CHANGELOG.md).

Before anything public is removed, using it gives a `DeprecationWarning` that names the replacement,
for at least one minor version.

To hold your answers fixed, pin the exact version and read the changelog before you move it.

## Security

The core opens no files or connections and runs no code from what it reads. The length of an amount, a
header and a row's name is capped; a text to search may be of any length, and takes time in proportion. To report a vulnerability, see [SECURITY.md](https://github.com/steephanselvaradjou/amount-wrangler/blob/main/SECURITY.md).

## Contributing

A wrong reading is the most useful thing to report: there is a
[form for it](https://github.com/steephanselvaradjou/amount-wrangler/issues/new?template=wrong_reading.yml), and each one becomes a permanent test. See
[CONTRIBUTING.md](https://github.com/steephanselvaradjou/amount-wrangler/blob/main/CONTRIBUTING.md).

## License

MIT
