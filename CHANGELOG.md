# Changelog

## Unreleased

Corrections from reading 28 published reports from India, Pakistan, the UK, Germany, Australia,
Singapore and Hong Kong, and 31 results filed with the NSE. **All of these change answers.**

### Fixed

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

### Changed

- The message for broken digit grouping is shorter. The documentation and examples use currencies
  from around the world; what is read has not changed because of it.

### Added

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
