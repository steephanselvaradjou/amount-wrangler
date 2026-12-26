# Shared cases

What `format_amount` and `choose_unit` give, as plain JSON, so that code in another language can be held
to the same answers. Python's tests run every case.

- `format.json`: `value` is text, so that no digit is lost; `settings` are the arguments of
  `format_amount`, and one that is absent has its default.
- `choose_unit.json`: `values` with `null` for an empty one.

Two rules cause most differences. Halves round away from zero, on the number as it is written: 1.005 to two
decimals is 1.01, though a float holds slightly less. A value that rounds to zero has no minus sign.
