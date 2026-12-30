# How amounts are read

What the library promises, in any language. The rules are in the Rust core, `crates/amount-wrangler-core`, and
Python, JavaScript and Rust give the same answers. A test reads every table with the columns "Written", "With"
and "Answer" in this file and asks the library, so they are true of the version beside them.

**An amount is read exactly, or you are told why not. It is never silently wrong.** Every rule below follows
from that one.

## The four answers

| Status | Means | Reading it gives |
|---|---|---|
| ok | it says everything it needs to | the amount |
| assumed | something was assumed or is open; the notes say what | the amount, with a `confidence` below 1 |
| unclear | it has more than one sensible reading; `readings` lists them where that can be told | an error, `ambiguous` |
| refused | it is not one amount, or contradicts its header | an error, `not_an_amount` or a mismatch |

`diagnose` returns the answer. `parse_amount` (`parseAmount`) returns the amount or raises.

`confidence` is 1.0 if everything was written, 0.8 if something was assumed, and 0.5 if the currency is open.
A note alone does not lower it: a percentage under "in millions" is certain, and the note says that the
header was not used.

## What an amount is

| Part | |
|---|---|
| `low`, `high` | the exact number; the two differ only for a range |
| `kind` | an amount or a percentage, which never mix |
| `currency` | the ISO code, or none if it is not stated or is open |
| `currency_options` | what an open mark such as `$` could be |
| `basis` | gross, net or unspecified; never guessed |
| `approximate` | true for `~5`, `about 5` |
| `quantum` | the size of the last digit written: 100,000 for `5.0 million` |
| `confidence`, `notes` | how sure the reading is, and why |
| `text` | what was read |

Two amounts are equal if they mean the same: `5.0 million` equals `5,000,000`. `quantum`, `confidence`,
`notes` and `text` do not count.

## Numbers

| Written | With | Answer |
|---|---|---|
| `100` | | `100` |
| `100.00` | | `100.00` |
| `1,234.50` | | `1234.50` |
| `1.234,56` | | `1234.56` |
| `1'234.50` | | `1234.50` |
| `1,23,456` | | `123456` |
| `.5` | | `0.5` |
| `12,34,56` | | refused |
| `1.` | | refused |
| `1.234` | | unclear |
| `1.234` | decimal mark: , | `1234` |
| `1.234` | decimal mark: . | `1.234` |
| `12,50` | | unclear |
| `1e6` | | refused |
| `NaN` | | refused |
| `Infinity` | | refused |

- **Exact:** every digit is kept, and no step goes through a floating-point number. JavaScript gets values as
  text for that reason. The length of a number has no limit but that of the text.
- **Zeros:** the ones at the end are kept as written, so `100.00` stays `100.00`, and equals `100`.
- **Grouping** has to be right for one of `1,234,567`, `1.234.567`, `1 234 567`, `1'234'567` and `12,34,567`.
- **Either mark:** `1.234` is unclear, since a dot groups thousands in many countries. `1,234` is 1234, unless
  its header is in a language with a decimal comma.

## Signs

| Written | With | Answer |
|---|---|---|
| `-5` | | `-5` |
| `−5` | | `-5` |
| `–5` | | `-5` |
| `(5)` | | `-5` |
| `-(5)` | | refused |
| `5-` | | refused |
| `-0` | | `0` |

In a sentence, brackets around an amount do not make it negative. Around a bare one, such as `($510)`, a note says
that they might. A dash with a space after it is a minus only where the amount stands alone, on its line or after a
colon. In `Revenue - €5 million` it belongs to the sentence, and a note says so.

## Scales

| Written | With | Answer |
|---|---|---|
| `2.5bn` | | `2500000000` |
| `€5M` | | `5000000` EUR |
| `€5m` | | `5000000` EUR |
| `5m` | | unclear |
| `50 L` | | unclear |
| `₹50 L` | | `5000000` INR |
| `3,4 Mrd. €` | | `3400000000` EUR |
| `TEUR 478` | | `478000` EUR |
| `₹1,250.00 Cr` | | unclear |
| `₹1,250.00 Cr` | cr: crore | `12500000000` INR |
| `5 lakh crore` | | `5000000000000` |
| `5 million million` | | refused |
| `$ 5 mil` | | refused |
| `US$5-million` | | refused |

A letter that is also something else, such as `m` for metres, needs a currency beside it. A unit that is not
known, or is misspelt, is refused and never dropped.

## Currencies

| Written | With | Answer |
|---|---|---|
| `US$5` | | `5` USD |
| `CHF 5` | | `5` CHF |
| `$5` | | `5` open `open_currency` |
| `¥5` | | `5` open `open_currency` |
| `$5` | default currency: USD | `5` USD |
| `$5` | default currency: CLP | `5` CLP |
| `$5` | default currency: EUR | `5` open `open_currency` |
| `€5` | default currency: USD | `5` EUR |
| `5` | default currency: USD | `5` USD `default_currency` |
| `$5€` | | refused |
| `5 million US$` | | `5000000` USD |
| `TT$5` | | refused |
| `5 million kroner` | | `5000000` open `open_currency` |

## Ranges, percentages and other words

| Written | With | Answer |
|---|---|---|
| `€5-6 million` | | `5000000` to `6000000` EUR |
| `6-5` | | refused |
| `€5 to €10 million` | | `5000000` to `10000000` EUR `shared_scale` |
| `€5 to €185 million` | | unclear |
| `5%` | | `5` percent |
| `25 bps` | | `0.25` percent |
| `~€5` | | `5` EUR approximate |
| `c. £5m` | | `5000000` GBP approximate |
| `€5 net` | | `5` EUR net |
| `€5 net` | basis: gross | refused |
| `over €5 million` | | refused |
| `negative €5 million` | | refused |
| `five million` | | refused |

## Under a table header

| Written | With | Answer |
|---|---|---|
| `5` | header: (US$ in millions) | `5000000` USD |
| `5%` | header: (US$ in millions) | `5` percent `percent_not_scaled` |
| `5k` | header: (US$ in millions) | `5000` USD `own_scale` |
| `€5` | header: (US$ in millions) | refused |
| `6.11` | header: (US$ in millions, except per share data); row: Earnings per share | `6.11` USD `left_out` |
| `6.11` | header: (US$ in millions, except per share data) | `6110000` USD `exceptions_not_checked` |
| `120` | header: (US$ in millions); row: Employees | unclear |
| `120` | header: (US$ in millions); row: Bluebirds | `120000000` USD `assumed_money` |
| `120` | header: (US$ in millions); row: Total stores | `120000000` USD `assumed_money` |
| `120` | header: (US$ in millions); row: Common stock outstanding | `120000000` USD `assumed_money` |
| `120` | header: (US$ in millions); row: Sales reps | `120000000` USD `assumed_money` |
| `120` | header: (US$ in millions); row: Sales (tonnes) | unclear |
| `$5` | header: (CLP in millions) | `5000000` CLP |
| `1,234` | header: (Mio. €) | unclear |
| `5` | header: Revenue | unclear |
| `5` | header: $ Millon | unclear |
| `5` | header: US$'000 000 | `5000000` USD |
| `5` | header: US$ (1,000) | unclear |
| `5` | header: £000m | unclear |

The header is part of the reading. The row's name says whether an exception applies to it, and whether it is
money at all. One word that money shares with other things is not enough for that: `Total assets` is money, while
`Total stores` gets the note. So does `Sales reps`: what counts is the noun that the row is named after. A unit in brackets, as in `Sales (tonnes)`, says that it is not. A cell with its own scale or a percent sign is clear without its header.

## Blank cells and whole columns

`-`, `nil` and an empty cell are no amount: reading one alone is refused. In a column they are counted as blank and left
empty, never read as 0, because some tables mean "none" by them and some "not known".

Reading a column never stops at a bad cell. The result has an amount or nothing for each cell, a list of the cells
to look at, and notes that hold for the whole column. It raises only if the header itself is unclear, or if the
column's name contradicts it: another scale or currency, or a name that is not money, such as `Employees`, `Rank` or
`FY24 %`. A name that says nothing known, such as `Bluebirds`, gives each amount the note `assumed_money`, unless the
row's name shows that it is money. `2025`, `Q1 2024` or `Amount` do not. Taking plain numbers out of a column raises if the cells do
not all mean the same kind of thing, since numbers alone have nowhere to say that one of them is in dollars.

## Amounts in a text

An amount in a text is a number with a currency, a scale or a percent sign. Plain numbers, dates and codes are not.
Each has its place in the text: in characters in Python, in UTF-16 units in JavaScript and in bytes in Rust, so
that a slice of the text gives the amount in each of them.

What changes the meaning is reported beside the amount: `over` as its `limit`, `about` as approximate, `net` and
`gross` as its basis, `per share` as a note. What looks like an amount and cannot be read is reported, not
left out. "Negative" or "minus" beside an amount is its minus, with the note `minus_in_words`. The sign is unclear in
`plus or minus 5%`, and in `€10 million minus €3 million`, where the word subtracts. "A negative impact of €5 million" and
"a loss of €5 million" are 5 million with the note `loss_in_words`, since the source may have them below zero. So is the
figure that a loss came from or is compared with: both in "net loss narrowed from €9 million to €5 million" and in "a net
loss of €5 million, compared with €9 million". The €4 million in "net loss narrowed by €4 million" is a change and no loss.
A unit that the text states once is used only if you pass it as the header.

Limits, "about" and losses are known in English, French, German, Spanish, Italian, Portuguese, Dutch, Swedish, Norwegian,
Danish, Polish and Finnish. The end of a range written out in one of the others, such as `zwischen 3 und 5 Mio. €`, is a
limit too. In the rest of the world's languages, and for Polish `do` and German `minimal`, which mean other things as
well, the amount is read without them.

## Adding and comparing

Amounts are added, subtracted and compared only if they mean the same thing. Different currencies, gross with net, and
a percentage with an amount are errors; so is a range, which has no single value. Sums are exact.

If only one of the two states its currency or basis, it is taken to hold for both, with a note and a lower
`confidence`. In strict mode that is an error. `compare` in JavaScript is strict unless told otherwise, since -1, 0
and 1 leave no place for a note; Python gives a warning there.

A figure **agrees** with its source if it is the source, or the source rounded to the digits that the figure shows. It
works one way: a figure with more digits than its source does not agree. Rounding by more than 5% gets a note.

## Writing

What is written without `digits` reads back as the same amount, but for the 20 currency codes that are also
words, such as `ALL` and `TOP`: `ALL 5` is refused. With them, halves round away from zero, on the
number as it is written: 1.005 becomes 1.01. A `~` marks what rounding changed. An amount that would be cut to
zero keeps two digits: 4,000 euros in millions is `€0.004 M`.

Rupees are written in lakh and crore, everything else in thousands, millions, billions and trillions, unless you choose.
[`tests/fixtures/format.json`](../tests/fixtures/format.json) and [`tests/fixtures/choose_unit.json`](../tests/fixtures/choose_unit.json) are examples as data.

## Letters and spaces

- **Capitals** do not count, except where they carry meaning: `M` and `m`, `Cr`, currency codes.
- **`İ` and `ı`** count as `i` in a header or a row's name. In an amount they are not letters of any unit, so it is
  refused. Nothing depends on the language of the computer.
- **Spaces:** no-break and narrow spaces are spaces, so `5 million` may be written with any of them.
- **Digits** are 0 to 9. Others, such as `١٢٣` and `１２３`, are refused.
- **Half a surrogate pair** is read as `�`, which is refused in an amount.

| Written | With | Answer |
|---|---|---|
| `5 MILLION` | | `5000000` |
| `5 mıllıon` | | refused |
| `5` | header: (US$ in mıllions) | `5000000` USD |
| `１２３` | | refused |
| `5億` | | refused |

## Limits

An amount may have 200 characters, a row's name 500 and a header 2,000. Longer ones are refused, so that no
text can make reading slow. Texts for `find_amounts` and `check_text` may be of any length, and take time in proportion
to it. A text that is still too involved for the patterns is refused with a reason, and is not taken to hold nothing.

## Codes

Errors and notes have a code for programs. A code never changes its meaning; the words beside it may change in any
version.

| Error | When | Python | JavaScript |
|---|---|---|---|
| `not_an_amount` | the text is not one amount | `NotAnAmount` | `NotAnAmount` |
| `ambiguous` | it has more than one sensible reading | `AmbiguousAmount` | `AmbiguousAmount` |
| `currency_mismatch` | the currencies differ | `CurrencyMismatch` | `MismatchError` |
| `basis_mismatch` | one is gross and the other net | `BasisMismatch` | `MismatchError` |
| `kind_mismatch` | one is a percentage and the other an amount | `TypeMismatch` | `MismatchError` |
| `range_not_supported` | a range has no single value | `RangeNotSupported` | `RangeNotSupported` |
| `too_far_apart` | an exact sum would have thousands of digits | `AmountError` | `AmountError` |
| `setting` | a setting is wrong, such as an unknown currency code | `ValueError`, `TypeError` | `TypeError` |

| Note | Says |
|---|---|
| `exceptions_not_checked` | the header leaves some rows out, and no row's name was given |
| `row_scale` | the row's name states a scale of its own |
| `assumed_money` | the row's name does not say that it holds money; the header does |
| `left_out` | the header's scale does not reach this row |
| `read_as_credit` | `Cr` was read as a credit |
| `read_as_crore` | `Cr` was read as crore |
| `percent_not_scaled` | the header's scale is not for a percentage |
| `own_scale` | the amount's own scale was used, not the header's |
| `default_currency` | no currency was written, and the default one was used |
| `open_currency` | the mark stands for several currencies |
| `shared_scale` | the first number of a range was taken to share the scale of the second |
| `stated_unit` | the text says that its amounts are in a unit, and this one was read as it stands |
| `letter_as_scale` | a letter was taken for a scale, though nothing says that this is money |
| `limit` | a word such as "over" makes it a limit |
| `rate` | what follows makes it a rate, such as "per share" |
| `in_brackets` | it stands in brackets, which may make it negative |
| `dash_before` | a dash before it was taken as part of the sentence, not as a minus |
| `minus_in_words` | "minus" or "negative" beside it was taken as its minus |
| `loss_in_words` | a word such as "loss" may put it below zero; it was read as it is written |
| `basis_before` | "gross" or "net" before it was taken to be about it |
| `scale_from_list` | the scale at the end of a list was used |
| `as_written` | it was read as it stands, and not in the unit of the text |
| `unit_of_text` | the unit of the text was used |
| `currency_assumed` | a currency that only one of two amounts states was used |
| `basis_assumed` | only one of two amounts says gross or net |
| `rounding` | rounding moved the amount by more than 5% |
| `two_sources` | the ends of a range are two sources |
| `missing` | no source has the figure |
| `not_read` | the figure could not be read |
| `not_the_limit` | the figure is a limit, and no source is exactly it |
| `other_basis` | a source has the figure as net where it is gross, or the other way round |
| `other_sign` | a source has the figure with the other sign |
| `no_scale` | nothing states a scale or a currency for the column |
| `left_empty` | cells with a dash or "nil" were left empty |
| `currency_missing` | some cells of the column state a currency and others do not |
| `other` | a note that did not come from this library |

## Changing a rule

1. Write the case first, with the answer worked out by hand: see [CONTRIBUTING.md](../CONTRIBUTING.md).
2. Change the rule in the Rust core, and this document if it says otherwise.
3. Compare every answer with the last release, and list each change under *Changes answers* in the changelog.

[What counts as a breaking change](../README.md#what-counts-as-a-breaking-change) says which version it may go in.
