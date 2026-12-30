# Benchmark

`corpus.jsonl` holds amounts as people write them, with the answers worked out by hand from
the rules below, before the parser existed. `heldout.jsonl` was written from the same rules
by an author who had not seen the parser or the corpus. `filings.jsonl` holds headers, row labels
and cells as printed in published reports, collected after 0.1.0; the parser was corrected where
it got them wrong, so its score there shows that they are fixed, not how it does on new ones.
`review.jsonl` is the same for the faults that a review of the code found after 0.1.0.

`annual_reports.jsonl` holds rows from the annual reports (10-K) of US companies, with the nearest text
that states a unit as the header. The answers are the values the companies tagged in the reports
themselves. The rows were picked at random, a few from each company, and 14 were left out: rows named
only `Interest rate` or the like, which are refused, and a total loss printed on a row named "per share".

The better test was made before that file. The rules were corrected on 38 reports, and then run on 33
others that nobody had looked at. Of the 53,019 amounts of money tagged there, 9,545 had no text about a
unit near them. The other 43,474:

| | 0.2.0 | corrected |
|---|---:|---:|
| Right | 96.0% | 98.0% |
| Refused | 3.2% | 1.7% |
| Wrong, with a note | 0.6% | 0.2% |
| Wrong, without one | 84 | 14 |

What those 33 showed was corrected afterwards, and is not counted in the table.

The headers of other European languages were tested the same way: the rules were written from the
reports of 20 companies in ten countries, and then run on 19 others. Those had 5,396 tagged amounts of
money. For 2,577 the text around them gave no single number or no unit. The other 2,819:

| | 0.2.0 | with the languages |
|---|---:|---:|
| Right | 47.6% | 97.6% |
| Refused | 52.3% | 2.3% |
| Wrong, without a note | 3 | 1 |

About two thirds of the right ones come with a note, because the names of their rows are not known to be money.
German was tested later, on 31 Austrian reports. The rules for tables were not changed for them, and
nothing in this test had been seen before. The tables of 5 could not be taken out of the file. In the
other 26, of 7,725 amounts of money in tables, with the nearest text that
names a unit as the header, 93.5% were right, 6.2% were refused and 26 were wrong. 20 of the 26 had a line
about earnings per share for a header, and the other 6 look like slips in the tags. The figures for
sentences are in the main README. `german_reports.jsonl` holds four rows from each report, picked
at random. Rows with digits split by the PDF, or with a footnote for a header, were left out.
`european_reports.jsonl` holds rows from all 39 reports, picked at random, with the companies' own values.
`languages.jsonl` holds the phrases, and its answers are worked out by hand.

The tables were run with one header for the whole table. Percentages, prices and numbers of shares in a column of
their own are often scaled then, since the row's name does not say what they are. Give each column its
own header.

Four answers in `review.jsonl` changed after 0.2.0, because their language is read now: `R$ mil`, `(em
milhares de reais)`, `(en miles de €)` and `tys. zł`. Two answers in `corpus.jsonl` changed after 0.2.0: a header whose only currency is in an amount, such as
`Revenue grew ₹5 crore`, has no answer now. Two others changed after 0.1.0: a plain number under a
header that states no scale or currency (`Revenue`) now has no answer. It used to be taken as written.

    python benchmarks/run.py                     # amount-wrangler, and any other reader installed
    python benchmarks/run.py --file heldout.jsonl
    python benchmarks/speed.py                   # time per cell

## Speed

The best time for each job on texts not seen before, all four on one Windows laptop with Python 3.13 and
Node.js 22. Compare the columns with each other and not with another computer.

| milliseconds | calls | Python 0.4.0 | Python | JavaScript | Rust |
|---|--:|--:|--:|--:|--:|
| amounts, mixed | 3,000 | 21.6 | 10.2 | 28.1 | 5.5 |
| amounts, ranges | 3,000 | 533.2 | 14.4 | 37.4 | 10.1 |
| not amounts | 3,000 | 116.9 | 18.1 | 119.4 | 4.4 |
| cells under a header | 3,000 | 14.3 | 7.8 | 20.7 | 2.7 |
| cells, 60 row names | 3,000 | 57.0 | 7.9 | 25.3 | 3.6 |
| cells, all rows different | 3,000 | 1668.6 | 112.0 | 217.3 | 56.2 |
| headers, all different | 515 | 217.2 | 38.4 | 38.0 | 27.1 |
| sentences, find | 3,000 | 899.5 | 115.3 | 176.0 | 73.7 |
| one text of 200 KB, find | 1 | 711.4 | 104.8 | 151.7 | 77.5 |
| sentences, check | 1,000 | 457.8 | 61.6 | 99.4 | 27.5 |
| write | 3,000 | 59.2 | 8.9 | 31.7 | 4.0 |
| compare two amounts | 3,000 | 46.4 | 8.7 | 51.6 | 1.5 |

- **Python** calls the Rust core, and is 2 to 35 times faster than 0.4.0, which was written in Python. The
  most is gained on ranges, long texts and new row names.
- **JavaScript** runs the same core as WebAssembly, and takes about 0.01 ms for one amount. On sentences, long texts
  and headers it takes 1 to 2 times as long as Python, and on single short amounts about 3 times. There most of the
  time goes into handing text over and back, which Python does without, and `readColumn` does once for a whole table.
- **A text that is no amount** costs JavaScript most, because `parseAmount` throws, and an error with its stack takes
  longer than the reading. `diagnose` gives the reason without one, in a third of the time.
- **The first use** of each kind takes longer, because its patterns are set up then. In Python that is 15 to 35 ms for
  the first header, row name and sentence. In JavaScript it is 100 to 150 ms for a header and 40 to 70 ms for a row name
  or a sentence, and loading the core takes about 45 ms.
- A browser does nothing else while it reads. For 100,000 amounts or more, use a Web Worker.

`benchmarks/languages.py` makes this table; the top of the file says how.

## What the answers mean

One case is one string holding one amount, sometimes with the table header it sits under.
A reader can do three things with it: give the right answer, say it is unclear, or give a
wrong answer without saying so. Only the last does damage, so it is counted separately.

## Rules

**Value.** The full number in base units: `5.2 million` is `5200000`. A percentage is the number
of percent: `12.5%` is `12.5`, `25 bps` is `0.25`.

**Scales.** k/K/thousand 10^3; lakh/lac/L 10^5; M/Mn/MM/million 10^6; crore/cr/Cr 10^7;
B/Bn/billion/Mrd/Mld 10^9; Tsd 10^3; Mio 10^6; the words for these in the languages of `languages.jsonl`; tn/trillion 10^12; thousand crore 10^10; lakh crore 10^12.
Parts in falling order add up: `1 crore 25 lakh`.

**Unclear value: no answer.** The text has two sensible readings with different values:

- `5L`, `5m`, `5T`, `5b`, `5mm`: a lone letter that is also a physical unit, with no currency.
  With a currency it is a scale: `₹5L`, `$5m`. `50k`, `5M`, `5B`, `5MM` are scales on their own.
- `1.234`: a decimal, or a thousand written with a dot. The same for `$1.234`, `€1.234`,
  `USD 1.234`. Clear when something settles it: a rupee or pound sign, a scale word
  (`1.234 million`), a percent sign, a table header with a scale, a leading zero (`0.234`),
  four or more digits before the dot (`1234.567`), or a comma as well (`1,234.567`).
- `12,50`: a decimal comma, or a mistyped group.
- `1,23,456.00 Cr`: digits grouped *and* exactly two decimals, then the short form Cr. That is
  how a bank statement writes a credit, and also how a report writes crores. The full word
  `crore` is always clear, and so is `₹5.2 Cr`, `₹482.50 Cr` or `₹5,200 Cr`.
  A rupee sign does not settle it: `₹1,23,456.00 Cr` is unclear too.
- `90-1.2 Cr`: a range whose first number cannot share the scale of the second.
- `2 crore 50`: a trailing number with no scale.
- `12 500`: one number with a space in it, or two numbers. Clear with a currency in front
  (`€12 500`), a decimal comma (`1 234,56`), a non-breaking space or an apostrophe (`1'234`).
- `1.234` and `1,234` with a scale from a language that has a decimal comma (`1.234 Mio. €`, or
  under `in Mio. €`): 1234 or 1.234.

**Not an amount: no answer.** Empty text, words, dates, `nil`, one-sided bounds (`over 5 Cr`,
`5 Cr+`), broken grouping (`1,0000`), a debit (`500 Dr`), units, two unrelated amounts,
two different currencies, digits that are not 0-9.

"Unclear" and "not an amount" count the same: the right answer is to give none.

**Currency.** `₹` is INR, `€` EUR, `£` GBP, `US$` USD, and ISO codes are themselves. `$` alone
and `Rs` alone are shared by several countries: the value is still given, and the currency is
reported as open (`"currency": null, "currency_open": true`). `US$`, `S$`, `A$`, `C$`, `HK$` and `NZ$`
are clear; the words "dollars" and "rupees" are as open as the symbols. With no mark at all the
currency is `null`. A default currency setting fills in a missing one and settles an open one,
unless it is not one of the mark's currencies: `$` with INR as the default stays open.

**Negatives.** `(1,200)` and `-1,200` are -1200. **Approximate:** `~`, `≈`, `approx`, `about`,
`around`, `roughly`, `nearly`, `circa` before the amount, or `approx` after it.

**Ranges.** `50-60k` is 50,000 to 60,000: the scale is shared. `₹50,000 - 1 lakh` is not shared.

**Headers.** `(₹ in crore)` scales every plain number below it and gives it a currency. It does
not touch a percentage. A cell with its own scale keeps it, and takes only the currency.
A `$` or `Rs` on one side is settled by a full currency on the other. A cell whose currency contradicts
the header has no answer. `except per share data` leaves out rows whose label is per share;
those keep the currency. `except share data` leaves out per share rows and numbers of shares. A
per share row under a header that says nothing about per share data has no answer, and neither has
a ratio, a percentage, rate, margin or growth without its sign, a face value, a number of days or a
number of things: the header is about amounts of money. `excluding GST` says how the figures were
worked out: every row is scaled, and only a row named for that tax is unclear. A cell that needs no header (`45%`, `₹4 crore`) is clear in any row.
`in 100 million yen` is a unit of 10^8; `(100 million yen)` and `RMB 10,000` may be amounts, so they have no answer. A unit that is not understood or misspelt, a plain number under a header that states no scale, and figures "rounded to the nearest thousand", have no answer. `12,50` stays unclear under any header, and a lone dash is not an amount.

## Case format

    {"id": "...", "category": "...", "text": "₹5.2 Cr",
     "header": "optional", "label": "optional row label", "default_currency": "optional", "decimal_mark": "optional",
     "expect": {"low": "52000000", "high": "52000000", "kind": "amount" | "percent",
                "currency": "INR" | null, "currency_open": false, "approximate": false}}

`"expect": null` means the right answer is to give none.
