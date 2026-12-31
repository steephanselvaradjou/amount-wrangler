# Changelog

## 0.5.0b1 — 2026-12-31

A trial version, for those who ask for it. JavaScript and Rust call it 0.5.0-beta.1.

### Changes answers

Wrong without saying so, in 0.4.0 too. **If you use `find_amounts`, `check_text`, row names or `read_column`, see the
first three:**

- `find_amounts` and `check_text` read `negative €5 million`, `minus 5%` and `€5 million negative` as below zero, with the new note
  `minus_in_words` and at confidence 0.8. They gave plus 5 million at confidence 1.0, so a text that said "EBITDA was
  negative €5 million" passed the check against a source with plus 5 million. The sign of `plus or minus 5%`,
  `±5%` and `€10 million minus €3 million` is unclear.
- A row is no longer taken for money because of one word that money shares with other things. `Common stock
  outstanding`, `Net leasable area` and `Total stores` are scaled with the note `assumed_money`, at 0.8. They had
  none, and neither had `Sales reps`, `Paid clicks` and others named after something that is no money. `Sales (tonnes)` and `Exchange rates (USD/EUR)` raise. Of the 922 row names from reports in the benchmark, 50 get the
  note that did not.
- `read_column` with a header raises for a column named `Shares outstanding`, `FY24 %`, `Margin`, `Notes`, `Year` or `Rank`. It
  scaled them. A name that is not known, such as `Europe`, gets the note that rows get, unless the rows are known
  to be money.
- `find_amounts` reports the limit in `in excess of £5m`, `north of £5m`, `£5m at most` and `£5m maximum`, and marks `c. £5m`, `some £5m` and
  `£5m or so` as approximate. It read them as exact. It finds `c£5m`, and `parse_amount` reads `c. £5m`.
- `find_amounts` and `check_text` give an amount beside a word such as "loss", as in `a net loss of €5 million`, the new note
  `loss_in_words` and confidence 0.8. The value is as it was: 5 million, though the source may have it below zero. So do both
  figures of `net loss narrowed from €9 million to €5 million` and `a net loss of €5 million, compared with €9 million`.
- `find_amounts` knows limits, "about" and losses in French, German, Spanish, Italian, Portuguese, Dutch, Swedish,
  Norwegian, Danish, Polish and Finnish: `mindestens 5 Mio. €`, `environ 5 M€`. It read most of them as exact, and
  `ao menos €5 milhões` ("at least") as below zero. The 5 in `zwischen 3 und 5 Mio. €` is a limit too.
- `find_amounts` reads the dash in `Revenue - €5 million` and `Authorized – 4.6 billion shares` as part of the
  sentence, with the new note `dash_before` and at confidence 0.8. It gave minus 5 million. A minus right before
  its amount, or in front of an amount alone on its line, is still one.
- `find_amounts` keeps the currency of `5 million US$`, `5 Mio. US$` and `USD$5 million`, which it dropped, and
  finds `500 US$`. Dollars that it does not know, as in `TT$5 million`, are found and refused.
- `find_amounts` finds `US$5-million` as a whole and refuses it, as `parse_amount` does. It gave US$5. `10-million-euro`
  and `5-percent` are found too.
- The headers `R'000 000` and `US$ 000 000` are millions. They were read as thousands.
- The headers `₹ in '00`, `US$ (1,000)`, `$ (add 000)` and `£000m` raise. Part of what they say was ignored.
- `find_amounts` finds an amount in words, and the "in millions" that a text states, however long the text is. In
  texts of 50,000 characters and more it could miss them.
- `5 million kroner` is written as that. It was written as `5 million`.

Refused or left open before:

- `$` is in Chilean, Colombian or Argentine pesos, or in the dollars of the Caribbean and others, if the header or
  `default_currency` says so. `default_currency="CLP"` was ignored, and `$5` under `(CLP in millions)` refused.

### The rules are in Rust now, for Python and JavaScript

- The Python package calls a core written in Rust. Of 171,737 answers, to real reports, the tests and made-up
  texts, all but the 858 changed above are the same as those of 0.4.0. A finished package comes for Windows, macOS
  and Linux; elsewhere, `pip` needs a Rust compiler.
- Python is 2 to 35 times faster than 0.4.0. The amounts in 3,000 sentences take 0.12 seconds and not 0.8.
- The first header, row name and sentence of a process take 15 to 35 ms each, to set up the patterns. In 0.4.0 that
  was part of the import, which takes a third of the time now.
- Python 3.11 is the oldest supported.
- `Amount`, `Scale` and the functions stay as they were, and `dataclasses.replace` still works. The modules
  behind them, such as `amount_wrangler.parse`, are gone: import from `amount_wrangler`. A pickle made by
  an older version cannot be read. The two classes cannot be subclassed any more, setting a field raises an
  `AttributeError` that is no `FrozenInstanceError`, and settings such as `plain_numbers` take `True` and not `1`.
- New: a package for JavaScript and TypeScript, `npm install amount-wrangler`, and one for Rust. All three have
  the same rules, answers and version.
- `total` takes a hundredth of a second for 8,000 amounts whose notes all differ. It took over two.
- `read_column` and `check_text` let other Python threads run while they work, as `find_amounts` does.
- `find_amounts` and `check_text` take time in proportion to the length of the text. Without a `$` in long lines, it grew
  much faster than that.
- A text that is too involved for the patterns is refused with a reason. It was taken to hold nothing.
- The MCP server has two more tools, `find_amounts` and `check_text`. `tool.definitions()` and `tool.run(name, arguments)`
  give them without MCP.
- The command line is the same program in Python and Rust. `amount_wrangler.__main__.main` returns 2 for a wrong option
  and does not raise `SystemExit`.
- The packages contain the licences of the crates that are compiled into them.
- Notes and errors have a `code` for programs, the same in every language, while their words may change. In
  Python a note is still text: `note.code` is new, and so is the class `Note`, which cannot be changed.
- [How amounts are read](docs/behaviour-specification.md) says what the library promises. Its examples are tests.
- There are finished packages for Alpine Linux, and for Linux and Windows on ARM.
- In the repository, the Python package is in the folder `python`, `benchmark` is now `benchmarks`, and `cases` is
  `tests/fixtures`. To install from GitHub, add the folder:
  `pip install "git+https://github.com/steephanselvaradjou/amount-wrangler#subdirectory=python"`.

## 0.4.0 — 2026-12-30

Amounts in longer texts: units that a text states once or at the end of a list, German reports, and
`check_text`, which finds the figures of a text that its data does not have.

### Changes answers

Wrong without saying so:

- `$5.25 to $185.10 K` is unclear. With a currency on both sides the first number may be written out in full,
  and it was read as $5,250. Where the ends are within ten times of each other, as in `$5 to $10 million`, the
  first still shares the scale, now with a note and at confidence 0.8. `$5-10 million` is as it was.
- `find_amounts` reads `$381` in `$381, $356 and $301 million` as 381 million, with a note. It was 381
  dollars. In `$434 and $1.2 billion`, whose amounts are more than ten times apart, `$434` is unclear.
- `find_amounts` reads the unit in `Mio. EUR 5`, `EUR 5,1 Mrd.ausgewiesen` and `$5 million.The`, and in
  `$5 million2` with a footnote. It gave 5 or raised. `5 million EUR 2024` leaves the year alone, and
  `2025/26 235,5 Mio. €` is 235.5 million, not 26,235.5 million.
- `find_amounts` sets the basis of `$5 million net`, `net $5 million` and `$5 million, net of tax`. The word was
  ignored. In `a $5 million net loss` it belongs to the loss, and the basis stays unspecified.
- The header `1 Milliarde Euro` raises. It was read as euros without a scale.
- `format_amount` never writes an amount as zero that is not: 4,000 euros in millions is `€0.004 M`, with two
  digits, and was `€0.00 M`. With `rounded_mark=False` nothing showed it. Four cases in `cases/format.json`
  are new for this and one has changed.

With a note now, and the same value:

- `find_amounts` on an amount without a scale, such as `$510`, in a text that says "in millions".

### Added

- `check_text(text, sources)` looks up every amount and percentage of a text in the data it was written from,
  and says which are `missing`, or `unclear`, as with another sign, gross against net, or in "over €5 million".
- `format_header("M", "USD")` is `(US$ M)`, for a column whose cells leave the unit out. `detect_scale` reads
  it back.
- A unit before its number, as German reports write it: `TEUR 478`, `T€ 450`, `MSEK 5`, `Mio. EUR 5`,
  `EUR 5 Mio.` in a sentence, `Euro 1.000,00`. After it: `5 MEUR`, `5 MSEK`. `1 Milliarde Euro` too.
  `TUSD 5` is still refused, since it may be thousands or trillions.
- `benchmark/german_reports.jsonl`: 120 rows from 30 German and Austrian reports, with the companies' own values.
- `find_amounts(text, scale="(US$ in millions)")`, for a text that states its unit once and then writes
  `$510`. In 40 US annual reports that its rules had not seen, 763 of 773 such amounts were right, and none
  was wrong without a note. Amounts per share, with cents or written out in full are left as they are.

### Faster

- Texts that differ only in their digits, such as `$12.5M` and `$48.3M`, go through the rules once. 3,000
  mixed amounts take about 0.05 seconds instead of 0.5, and 3,000 cells under a header 0.02 instead of 1.
  No answer changes. Ranges, and cells whose row names all differ, gain less.

## 0.3.0 — 2026-12-29

Corrections from the annual reports (10-K) of 71 US companies. Each number in them is tagged with its
scale, unit and value by the company itself, so the answers are not ours. Then headers in ten more
languages, checked the same way on the reports of 39 European companies.

### Changes answers

Wrong without saying so:

- `Dividends ($1.50 per share)` is money. Under `(in millions, except per share data)` it was left unscaled,
  as if it were per share.
- `Assets (in billions)` under a header in millions is in billions. The row's own scale was ignored.
- `Diluted earnings` and `Basic income/(loss)` raise under a header with a scale: they are usually per
  share. They were scaled.
- An amount in a header says nothing about the figures below it: `(last year: £0.4m)`, `Revenue grew ₹5
  crore` and `Dividends ($1.86 per share)` state no scale and no currency now. They gave the currency and
  no scale.
- `read_column` raises when the column is named for a ratio, a rate, a count or a figure per share and
  the header has a scale, as with `Effective interest rate` under `(in millions)`.

- `DKKt` was trillions of kroner. It is thousands, as are `TSEK`, `TNOK` and `t.kr.`, which were refused.
  `DKK 5t` is unclear.
- `Euro/000`, `€/000`, `£/000`, `€ x 1.000`, `i 1 000 NOK`, `tusen kr` and `duizenden euro's` were taken
  as no scale, and are read now. `(1 000 €)`, `tis. Kč` and `Hunderttausend Euro` were too, and raise.
- `en billions d'euros` was 10^9 and is 10^12 in French. It raises.
- `1,234` under `en millions d'euros` is unclear, since French has a decimal comma. It was taken as
  1234 million. `decimal_mark` settles it.
- `506 -645` is unclear: it may be two columns of a table. It was a range, as `506 - 645` still is.

Refused, and read now:

- Headers in French, Italian, Spanish, Portuguese, Polish, Dutch, Swedish, Norwegian, Danish, Finnish and
  more of German: `(en milliers d'euros)`, `€/migliaia`, `en miles de millones de euros` (10^9), `Em R$ mil`,
  `w tys. zł, o ile nie podano inaczej`, `x € 1.000`, `Mkr`, `mill. NOK`, `DKK mia.`, `tuhatta euroa`. Their
  figures may have a decimal comma, so `1,234` and `1.234` need `decimal_mark`.
- What such a header leaves out, as in `sauf données par action`. Rows named for a figure per share, a number
  of shares, a rate or staff are kept out of the scale in these languages too. Other rows get a note
  that they were taken to be money.
- Amounts with these words: `12,5 millions d'euros`, `NOK 5 mill.`, `500 tys. zł`.
- `Common stock, $0.01 par value; 5,000 shares authorized`, which is money under a header with a scale.
- `(Dollars in tables in millions, except per share amounts)`, and `Dollars in millions; shares in
  thousands`. Rows that count shares are unclear under the second.
- `5.875% notes due 2026`, `Impact of a 10% change`, `Occupancy`, `Interest rates`, `Tax at the statutory
  rate` and `Amortization of premium to interest expense`, some with a note.

Written differently:

- `format_amount` rounds halves away from zero, as spreadsheets and browsers do: 0.125 to two decimals is 0.13.
  They went to the even digit.

### Added

- `find_amounts(text)`: the amounts inside a longer text, each with its place and what `diagnose` says. A word
  that changes the meaning is reported with it, such as `over`, `about` or `per share`.
- `agrees(written, source)`: whether one figure is another, or the other rounded, and if not, why.
  `find_agreeing` checks one against many.
- `format_amount` takes `unit`, `symbol`, `unit_name`, `rounded_mark` and `step_down`, to write a whole column
  alike, and `choose_unit` picks the unit.
- `cases/`: what `format_amount` and `choose_unit` give, as JSON, for code in other languages.
- `benchmark/annual_reports.jsonl`: 539 rows from the US reports, and `benchmark/european_reports.jsonl`: 192
  rows from the European ones. `benchmark/languages.jsonl`: 113 cases in other languages.

### Fixed

- The description on PyPI, from the next release on. It showed "Math input error", because PyPI takes
  text between two dollar signs for a formula.

## 0.2.0 — 2026-12-26

Corrections from a review of the code, and from reading 28 published reports from Asia, Europe and
Australia and 31 stock exchange filings.

### Changes answers

Wrong without saying so:

- `Revenue excluding GST (₹ in crore)` lost its scale, as did every header with the scale after what
  it leaves out.
- `₹ Millon`, `$ mil`, `(Lkhs ₹)` and `B$ million` raise, and `£'m`, `₹ in 00,000`, `£'000,000`,
  `Rs.(000)`, `$ x 1,000`, `in Mrd. €` and `TEUR` are read. Most were taken as no scale.
- `Unit: 100 million yen` and `in RMB 10 thousand` were taken as no scale, and are read now.
  `(100 million yen)` and `RMB 10,000` raise, since they may be amounts.
- `(em milhares de reais)`, `en miles de €`, `tys. zł`, `¥ (百万円)` and `₹ Arab` raise. They were taken as no
  scale.
- A header that is itself an amount, such as `₹1,00,000` or `(US$1,000)`, and one with a word that is
  not understood after the currency, such as `₹ Zillions`, raise. They were taken as no scale.
- `Revenue (000)` is in thousands. It was taken as no scale, with a note.
- `R$ million` and `NT$ in thousands` were an open dollar. They are Brazilian reais and Taiwan dollars.
- `(RMB million)`, `(Millions of yen)`, `(in billions of won)` and `RM'000` now state their currency. They
  had the scale only.
- `500 T€` was 500 trillion. It is 500 thousand, as is `500 TEUR`.
- `1.234` under `in Mio. €` was 1.234 million, and in German it is 1,234 million. `1,234` has the same
  problem the other way round. Both are unclear now, as is `1.234 Mio. €`, and `decimal_mark` settles
  them.
- `Employees`, `Revenue growth`, `Operating margin`, `Debtor days` and the like raise under a header
  with a scale. A row whose name does not show that it is money gets a note.
- A misspelt or clipped unit raises wherever it stands: `Revenue (₹) Lkhs`, `Lkhs of ₹`, `USD, blns`,
  `Revenue ($) mil`. They were taken as no scale, as were `₹ 1000s` and `10,000s`, which are read now,
  and `$ 10^6` and `$ 1k`, which raise.
- `Debt/Equity`, `Net debt to EBITDA`, `Capex to sales`, `Dividend payout`, `Interest cover`,
  `Cost of equity`, `Share price` and the like raise under a header with a scale. `Gross margin`,
  `Average order value`, `Deferred revenue/income` and others that may or may not be money are
  scaled with a note.
- `GST payable` under `₹ in crore (excluding GST)` was not scaled. It is unclear now.
- Negative amounts, `-amount`, `abs()` and `format_amount` were rounded to the caller's decimal
  precision, 28 digits unless changed.
- `parse_amount` raises for a plain number under a header that states no scale or currency, such as
  `Revenue`. It used to add a note, while `read_column` raised. Leave the header out to keep the old
  reading.

From published reports:

- Rows that are not amounts of money are no longer scaled by the header. Under `Amount in (Lakhs)`,
  `Debt equity ratio` and `Face value of equity share capital` came out 100,000 times too large.
  They now raise `AmbiguousAmount`, unless the cell is clear without the header, as `45%` is.
- `(f) Basic earnings per share (in INR) [(a)/(b)]` is in rupees. "(b)" was read as billions.
- `except for share data` leaves out per share rows as well. They were unclear.
- `Shares issued` under a header that leaves out shares is unclear: it can be a number or an
  amount. It was taken as a number.
- `other than ongoing projects: Rs. in Lacs` is in lakhs. The scale was lost after "other than".
- `assets/ million`, `seven million` and "rounded to the nearest thousand" raise. The first was
  taken as no scale, the others as a scale.
- `US $` with a space is US dollars.

- `benchmark/review.jsonl`: the cases from the review. `tests/test_guards.py`: misspelt units in many
  header layouts, and names of ratios, prices and rates.
- `benchmark/speed.py`. Reading a cell takes about a quarter less time than before.
- `scripts/answer_sweep.py` lists every answer that differs between two versions. Each kind of
  difference it found against 0.1.0 is covered in these notes.
- What counts as a breaking change, in the README; `CONTRIBUTING.md`, `SECURITY.md` and a form for
  wrong readings.

### Changed

- `Amount` and `Scale` accept ISO 4217 codes only, in any case: `"inr"` is `"INR"`.
- `str()` and `format_amount` write gross or net, so the text reads back as the same amount.
- The message for broken digit grouping is shorter. The documentation and examples use currencies
  from around the world.

### Fixed

- `total()` warnings point at the caller's line.
- `Scale.apply` with a `Decimal` never finds its decimal point unclear.
- Very long headers and row names are refused at once. The time they took grew with the
  square of their length.

### Added

- Currency symbols and marks: `R$`, `NT$`, `₩`, `₦`, `₱`, `₺`, `฿`, `₫`, `₪`, `zł`, `kr`, `RM`, `Rp`, `R` and
  others, more currency names, and every ISO 4217 code.
- Numbers grouped with spaces or apostrophes, `1 234,56` and `1'234.50`, and the scales `Mrd`, `Mld`,
  `milliard`, `Tsd` and `thous`.
- `decimal_mark` and `cr` in `Scale.apply`, the command line and the MCP tool, whose errors
  already told you to pass them.
- `amount_wrangler.pandas.read_column` reads a pandas column using its header or its name, and
  lists the cells it did not read. Needs `amount-wrangler[pandas]`; the core still has no
  dependencies.
- `benchmark/filings.jsonl`: headers, rows and cells as printed in those reports.

## 0.1.0 — 2026-12-23

First version.

- `parse_amount` reads scales from thousand to trillion, lakh and crore, currencies, accounting
  negatives, ranges, approximate amounts and percentages, always as an exact `Decimal`.
- `detect_scale` reads the scale, currency and exceptions a table header states.
- `Amount` refuses to combine different currencies, gross with net, or a percentage with an
  amount. `strict_mode` refuses what is not stated, too.
- `diagnose` says why a text has no single reading, and what the readings are.
- `format_amount`, `Amount.to`, a command line, and an MCP server with one tool.
