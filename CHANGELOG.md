# Changelog

## Unreleased

Corrections from a review of the code, and from reading 28 published reports from India, Pakistan, the UK, Germany, Australia,
Singapore and Hong Kong, and 31 results filed with the NSE. **All of these change answers.**

### Fixed

Wrong without saying so:

- `Revenue excluding GST (₹ in crore)` lost its scale, as did every header with the scale after what
  it leaves out.
- `₹ Millon`, `$ mil`, `(Lkhs ₹)` and `B$ million` raise, and `£'m`, `₹ in 00,000`, `£'000,000`,
  `Rs.(000)`, `$ x 1,000`, `in Mrd. €` and `TEUR` are read. Most were taken as no scale.
- `R$ million` was an open dollar. It is Brazilian reais.
- `500 T€` was 500 trillion. It is 500 thousand, as is `500 TEUR`.
- `1.234` under `in Mio. €` was 1.234 million, and in German it is 1,234 million. It is unclear now,
  and `decimal_mark` settles it.
- `Employees`, `Revenue growth`, `Operating margin`, `Debtor days` and the like raise under a header
  with a scale. A row whose name does not show that it is money gets a note.
- `GST payable` under `₹ in crore (excluding GST)` was not scaled. It is unclear now.
- Negative amounts, `-amount`, `abs()` and `format_amount` were rounded to the caller's decimal
  precision, 28 digits unless changed.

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

- `benchmark/review.jsonl`: the cases from the review.

### Changed

- `parse_amount` raises for a plain number under a header that states no scale or currency. It used
  to add a note, while `read_column` raised.
- `Amount` and `Scale` accept ISO 4217 codes only, in any case: `"inr"` is `"INR"`.
- `str()` and `format_amount` write gross or net, so the text reads back as the same amount.
- The message for broken digit grouping is shorter. The documentation and examples use currencies
  from around the world.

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
