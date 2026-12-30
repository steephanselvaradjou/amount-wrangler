# amount-wrangler

Turn messy business amounts into exact values, and refuse to combine amounts that don't mean the same
thing. For JavaScript and TypeScript, in Node.js and in browsers.

An amount is read exactly, or you are told why not. It is never silently wrong.

```ts
import { diagnose, parseAmount } from "amount-wrangler";

parseAmount("US$2.5bn").value;     // "2500000000"
parseAmount("€1.234,56").value;    // "1234.56"
parseAmount("(1,234)").value;      // "-1234"

diagnose("1.234").readings;        // ["1.234", "1234"]: a decimal, or a thousand and something
```

Values are text, because a JavaScript number cannot hold most decimals: `0.1 + 0.2` is not `0.3`.
`amount.toNumber()` gives the closest number where that is good enough, as for a chart.

## Tables

A number in a table means nothing without its header, and not every row is in the header's unit.

```ts
import { parseAmount, readColumn } from "amount-wrangler";

const scale = "(US$ in millions, except per share data)";
parseAmount("391,035", { scale, label: "Net sales" }).value;    // "391035000000"
parseAmount("6.08", { scale, label: "Diluted EPS" }).value;     // "6.08"

const column = readColumn(["391,035", "-", "61,2.45"], { scale });
column.values();     // ["391035000000", null, null]
column.issues;       // the cell that could not be read, and why
```

## Adding and comparing

```ts
import { agrees, parseAmount, total } from "amount-wrangler";

const a = parseAmount("US$1.5M");
String(a.add(parseAmount("US$250k")));     // "US$1.75 million"
a.add(parseAmount("€1.5M"));               // throws MismatchError
a.compare(parseAmount("US$2M"));           // -1, for sort

agrees("€1.34 billion", "€1,343.1 million").how;    // "rounded"
```

## Texts

```ts
import { checkText, findAmounts } from "amount-wrangler";

const text = "Sales rose 12.4% to US$4.2 billion in 2025.";
findAmounts(text).map((found) => found.text);       // ["12.4%", "US$4.2 billion"]

// Does each figure come from the data the text was written from?
checkText(text, ["US$4,213,870,000", "11.4%"]).map((c) => c.status);    // ["missing", "ok"]
```

The folder [examples](https://github.com/steephanselvaradjou/amount-wrangler/tree/main/javascript/examples) has more,
such as a page without a bundler.

## Tools for AI agents

```ts
import { callTool, toolDefinitions } from "amount-wrangler";

toolDefinitions().map((tool) => tool.definition.name);    // ["parse_amount", "find_amounts", "check_text"]
callTool({ text: "Sales were US$4.2 billion." }, "find_amounts");
```

`toolDefinitions()` gives the name, description and JSON Schemas of each, and `callTool` answers with plain
data, also when an amount cannot be read.

## Loading

The core is a WebAssembly file of about 450 KB compressed. In Node.js it is read at the first call, from
beside the script. For browsers it is inside the script, which works with every bundler and without one, and
makes the script about 610 KB compressed. In both there is nothing to set up.

A program for Node.js that is itself packed into one file, as many serverless functions are, no longer has
the core beside it. Import `amount-wrangler/inline` there, which is the same with the core inside.

To load it yourself, and download a third less, use the slim entry:

```ts
import { init, parseAmount } from "amount-wrangler/slim";
import address from "amount-wrangler/amount-wrangler.wasm?url";    // as Vite writes it

await init(address);
```

A page with a content security policy has to allow `'wasm-unsafe-eval'`, whichever way it is loaded.

## Speed

One amount takes about 0.01 ms. The first of each kind takes longer, because its patterns are set up then: about
45 ms for an amount, with the loading, 100 to 150 ms for a header, and 40 to 70 ms for a row name or a sentence. Where
that matters, read one of each before the first user does. For the cells of a table, `readColumn` is
faster. If many of your texts are not amounts, `diagnose` takes a third of the time of an error that is thrown and
caught. A browser does nothing else while it reads, so use a Web Worker for 100,000 amounts or more. The
[benchmark](https://github.com/steephanselvaradjou/amount-wrangler/tree/main/benchmarks#speed) has more figures.

## Errors and notes

What cannot be read throws an `AmountError`: `NotAnAmount`, `AmbiguousAmount` with its `readings`,
`MismatchError` or `RangeNotSupported`. Each has a `code` that stays as it is, while the message may
change. `diagnose` gives the reason instead of throwing. What was read with an assumption has `notes`,
with codes too, and a `confidence` below 1.
[How amounts are read](https://github.com/steephanselvaradjou/amount-wrangler/blob/main/docs/behaviour-specification.md)
lists every code.

## More

The rules are those of the [Python package](https://pypi.org/project/amount-wrangler/): one core, written
in Rust, does the work in both. What is read and what is refused is in
[its documentation](https://github.com/steephanselvaradjou/amount-wrangler#readme).

## Building it

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked    # the version in crates/amount-wrangler-wasm
npm install
npm run build && npm test && npm run test:package
```
