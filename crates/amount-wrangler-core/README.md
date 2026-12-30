# amount-wrangler for Rust

Turn messy business amounts into exact values, and refuse to combine amounts that don't mean the same
thing. This is the Rust version of the Python library
[amount-wrangler](https://github.com/steephanselvaradjou/amount-wrangler): the same rules and the same
answers.

An amount is read exactly, or you are told why not. It is never silently wrong.

```rust
use amount_wrangler::{diagnose, parse_amount};

assert_eq!(parse_amount("US$2.5bn")?.low.to_string(), "2500000000");
assert_eq!(parse_amount("€1.234,56")?.low.to_string(), "1234.56");
assert_eq!(parse_amount("(1,234)")?.low.to_string(), "-1234");

// 1234, or 1.234?
let unclear = diagnose("1.234");
assert_eq!(unclear.status.as_str(), "unclear");
assert_eq!(unclear.readings, ["1.234", "1234"]);
# Ok::<(), amount_wrangler::Error>(())
```

## Tables

A `Reader` holds what you know: the header, the currency, the decimal mark. It works the header out once
and then reads the whole column.

```rust
use amount_wrangler::Reader;

let column = Reader::new().header("(US$ in millions, except per share data)");
assert_eq!(column.row("Total net sales").read("391,035")?.to_string(), "US$391.035 billion");
// The header leaves this row out, so the figure is not in millions.
assert_eq!(column.row("Diluted earnings per share").read("6.08")?.to_string(), "US$6.08");
// And a ratio is no amount of money.
assert!(column.row("Current ratio").read("0.87").is_err());
# Ok::<(), amount_wrangler::Error>(())
```

A whole column at once, with a list of the cells to look at:

```rust
use amount_wrangler::{Cell, Reader, Unstated};

let cells = ["391,035", "-", "61,2.45"].map(Cell::Text);
let column = Reader::new().read_column(Some("2024 (US$ in millions)"), &cells, &[])?;
assert_eq!((column.blank, column.unread()), (1, 1)); // a dash is not zero
assert_eq!(column.issues[0].row, 2);
// Numbers without a currency beside them: an error if one cell were in euros.
assert_eq!(column.values(Unstated::Assume)?[0], Some(391_035_000_000i64.into()));
# Ok::<(), amount_wrangler::Error>(())
```

## Adding and comparing

```rust
use amount_wrangler::{agrees, parse_amount, total, How, Tolerance, Unstated};

let amounts = [parse_amount("US$1.5M")?, parse_amount("US$250k")?];
assert_eq!(total(&amounts, Unstated::Assume)?.to_string(), "US$1.75 million");
// Dollars and euros do not add up.
assert!(amounts[0].add(&parse_amount("€1.5M")?, Unstated::Assume).is_err());

// Is it the same figure, rounded?
let answer = agrees(&parse_amount("€1.34bn")?, &parse_amount("€1,343.1M")?, &Tolerance::default());
assert_eq!(answer.how, How::Rounded);
# Ok::<(), amount_wrangler::Error>(())
```

What only one of two amounts states, such as the currency, is taken to hold for both, with a note in
the result. `Unstated::Refuse` makes that an error.

## Texts

```rust
use amount_wrangler::{check_text, find_amounts, parse_amount};

let text = "Sales rose 12.4% to US$4.2 billion in 2025.";
let found = find_amounts(text);
assert_eq!(found[1].text, "US$4.2 billion");
assert_eq!(&text[found[1].start..found[1].end], "US$4.2 billion");

// Does each figure in a text come from the data it was written from?
let sources = [parse_amount("US$4,213,870,000")?, parse_amount("11.4%")?];
let checked = check_text(text, &sources);
assert!(!checked[0].is_supported() && checked[1].is_supported());
# Ok::<(), amount_wrangler::Error>(())
```

## Features

- `tool`: the module `tool`, three tools for AI agents, `parse_amount`, `find_amounts` and `check_text`: their
  definitions as JSON Schema, and a function that answers a call as JSON.
- `cli`: the command line. `cargo install amount-wrangler --features cli`, then
  `amount-wrangler "€5.2 million"`.

## Beside the Python library

Both read by the same rules and give the same answers. What Python takes as keyword arguments, `Reader`,
`Format` and `Tolerance` take as methods or fields. Values are `Decimal`, a small type of this crate: exact,
of any length, with `to_string`, `parse`, `to_f64` and `to_i128`. `Found::start` and `end` count bytes, as
slices of a `str` do. Where Python warns that something unstated was assumed, the note is all there is here.

## Speed

3,000 mixed amounts take about 4 ms, and the amounts in 3,000 sentences about 0.1 s. The patterns are set up once in each
process, at the first use of each: the first header, the first row name and the first sentence take 15 to 20 ms each. The
[benchmark](https://github.com/steephanselvaradjou/amount-wrangler/tree/main/benchmarks#speed) compares this with the
Python and JavaScript packages.

## Licence

MIT
