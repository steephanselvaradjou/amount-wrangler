# Changelog

## 0.1.0 (unreleased)

First version.

- `parse_amount` reads Indian and international scales and grouping, currencies, accounting
  negatives, ranges, approximate amounts and percentages, always as an exact `Decimal`.
- `detect_scale` reads the scale, currency and exceptions a table header states.
- `Amount` refuses to combine different currencies, gross with net, or a percentage with an
  amount. `strict_mode` refuses what is not stated, too.
- `diagnose` says why a text has no single reading, and what the readings are.
- `format_amount`, `Amount.to`, a command line, and an MCP server with one tool.
