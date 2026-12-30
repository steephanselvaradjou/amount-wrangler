# Shared cases

What `format_amount` and `choose_unit` give, as plain JSON, so that code in another language can be held
to the same answers. The tests of all three packages run every case.

- `format.json`: `value` is text, so that no digit is lost; `settings` are the arguments of
  `format_amount`, and one that is absent has its default.
- `answers.jsonl`: one question a line, with its `answer`: a sample of about 4,000 from real texts and
  made-up ones, on every part of the library. `scripts/compare.py` writes it.
- `corrected.jsonl`: the answers that differ from the last release on purpose. `scripts/compare.py accept` writes
  it, and CI allows these differences and no others.
- `choose_unit.json`: `values` with `null` for an empty one.

Two rules cause most differences. Halves round away from zero, on the number as it is written: 1.005 to two
decimals is 1.01, though a float holds slightly less. An amount that `digits` would
cut to zero keeps two digits instead: 4,000 euros in millions is 0.004, and 1,234 is 0.0012.
