import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { test } from "node:test";

import {
  agrees, AmbiguousAmount, Amount, AmountError, callTool, checkText, chooseUnit, detectScale, diagnose,
  findAgreeing, findAmounts, formatAmount, formatHeader, MismatchError, NotAnAmount, parseAmount,
  RangeNotSupported, readColumn, toolDefinition, toolDefinitions, total, version,
} from "amount-wrangler";

test("an amount is exact, has methods and does not change", () => {
  const a = parseAmount("€5.2 million net");
  assert.deepEqual([a.value, a.currency, a.basis, a.quantum], ["5200000", "EUR", "net", "100000"]);
  assert.equal(`${a}`, "€5.2 million net");
  assert.equal(a.to("thousand"), "5200");
  assert.equal(a.toNumber(), 5_200_000);
  assert.throws(() => { a.low = "1"; }, TypeError);
  assert.ok(new Amount(JSON.parse(JSON.stringify(a))).equals(a));
  assert.ok(parseAmount("$5.2 million").equals(parseAmount("$5,200,000")));
  assert.equal(parseAmount("12345678901234567890.12").value, "12345678901234567890.12");
});

test("amounts are added only if they mean the same", () => {
  const sum = parseAmount("US$1.5M").add(parseAmount("US$250k"));
  assert.equal(String(sum), "US$1.75 million");
  assert.equal(parseAmount("0.1").add(parseAmount("0.2")).value, "0.3");
  assert.equal(parseAmount("$5").subtract(parseAmount("$7")).value, "-2");
  assert.throws(() => parseAmount("$5").add(parseAmount("€5")), (e) =>
    e instanceof MismatchError && e instanceof AmountError && e.code === "currency_mismatch" && e.name === "MismatchError");
  assert.throws(() => parseAmount("€5 net").add(parseAmount("€5 gross")), { code: "basis_mismatch" });
  assert.throws(() => parseAmount("5%").add(parseAmount("€5")), { code: "kind_mismatch" });
  const mixed = parseAmount("€5").add(parseAmount("5"));
  assert.deepEqual([mixed.confidence, mixed.notes[0].code], [0.8, "currency_assumed"]);
  assert.throws(() => parseAmount("€5").add(parseAmount("5"), { strict: true }), MismatchError);
  assert.throws(() => total([parseAmount("€5"), parseAmount("5")], { strict: true }), MismatchError);
  const sorted = ["$5", "$3m", "$4k"].map((t) => parseAmount(t)).sort((a, b) => a.compare(b));
  assert.deepEqual(sorted.map(String), ["$5", "$4,000", "$3 million"]);
});

test("what cannot be read says why", () => {
  assert.throws(() => parseAmount("1.234"), (e) =>
    e instanceof AmbiguousAmount && e.readings.join() === "1.234,1234" && e.name === "AmbiguousAmount");
  assert.throws(() => parseAmount("n/a"), NotAnAmount);
  assert.throws(() => parseAmount("$5-6 million").value, RangeNotSupported);
  const d = diagnose("$5");
  assert.deepEqual([d.status, d.notes[0].code, d.amount.currencyOptions[0]], ["assumed", "open_currency", "USD"]);
  for (const wrong of [5, null, undefined, {}]) assert.throws(() => parseAmount(wrong), TypeError);
  for (const wrong of [{ decimalMark: ";" }, { cr: "x" }, { basis: "nett" }, { defaultCurrency: "XXX" }]) {
    assert.throws(() => parseAmount("5", wrong), TypeError);
  }
});

test("headers and rows", () => {
  const scale = "(US$ in millions, except per share data)";
  assert.equal(parseAmount("391,035", { scale, label: "Net sales" }).value, "391035000000");
  assert.equal(parseAmount("6.08", { scale: detectScale(scale), label: "Diluted EPS" }).value, "6.08");
  assert.equal(detectScale("Revenue"), null);
  assert.equal(parseAmount("5", { scale: { places: 3 } }).value, "5000");
  // The settings of one call are not those of the next.
  assert.equal(parseAmount("5").value, "5");
});

test("a column", () => {
  const column = readColumn(["391,035", "-", 6.08, null, "61,2.45"], {
    scale: "(US$ in millions, except per share data)", labels: ["Net sales", "Other", "Diluted EPS", "", "Tax"],
  });
  assert.deepEqual(column.values(), ["391035000000", null, "6.08", null, null]);
  assert.deepEqual([column.currency(), column.blank, column.unread, column.issues[0].row], ["USD", 2, 1, 4]);
  assert.throws(() => readColumn(["$5", "€5"]).values(), MismatchError);
  assert.throws(() => readColumn(["5"], { labels: ["a", "b"] }), TypeError);
});

test("texts", () => {
  const text = "😀 Sales rose 12.4% to US$4.2 billion.";
  const found = findAmounts(text);
  assert.deepEqual(found.map((f) => text.slice(f.start, f.end)), ["12.4%", "US$4.2 billion"]);
  const checked = checkText(text, ["US$4,213,870,000", parseAmount("11%"), ...findAmounts("12.4%")]);
  assert.deepEqual(checked.map((c) => [c.status, c.sources]), [["ok", [2]], ["ok", [0]]]);
  assert.equal(checkText("€9 million", [])[0].notes[0].code, "missing");
  assert.throws(() => checkText("x", "€5"), TypeError);
});

test("comparing with a source", () => {
  assert.equal(agrees("€1.34 billion", "€1,343.1 million").how, "rounded");
  assert.equal(agrees("€1 billion", "€1,343.1 million", { maxError: 0.05 }).how, "too coarse");
  assert.deepEqual(findAgreeing("€5", ["€4", "€5", "5"]).map((a) => a.index), [1, 2]);
  assert.throws(() => agrees("€5", "€5", { maxError: -1 }), TypeError);
});

test("writing", () => {
  const amounts = [2_500_000, 48_000, "310000", 7n].map((n) => Amount.of(n, "USD"));
  const unit = chooseUnit(amounts);
  assert.equal(formatHeader(unit, "USD"), "(US$ M)");
  const cells = amounts.map((a) => formatAmount(a, { unit, digits: 2, symbol: false, unitName: false }));
  assert.deepEqual(cells, ["2.50", "0.05", "0.31", "0.000007"].map((c, i) => (["", "~", "", ""][i]) + c));
  assert.equal(chooseUnit([null, NaN, undefined]), "one");
  assert.throws(() => formatAmount(amounts[0], { digits: 1.5 }), TypeError);
  assert.throws(() => formatAmount(amounts[0], { unit: "dozen" }), TypeError);
});

test("numbers that are not exact are refused", () => {
  assert.equal(Amount.of(1234.5).value, "1234.5");
  assert.equal(Amount.of(1e-7).value, "0.0000001");
  assert.equal(Amount.of(2n ** 80n).value, (2n ** 80n).toString());
  for (const wrong of [2 ** 60, NaN, Infinity, "5 million", "", null, true]) {
    assert.throws(() => Amount.of(wrong), TypeError, String(wrong));
  }
  assert.throws(() => new Amount({ low: "2", high: "1" }), TypeError);
  assert.throws(() => Amount.of(5, "banana"), TypeError);
});

test("the tool for agents", () => {
  assert.equal(toolDefinition().definition.name, "parse_amount");
  assert.deepEqual(
    toolDefinitions().map((tool) => tool.definition.name), ["parse_amount", "find_amounts", "check_text"],
  );
  const call = { text: "Sales were €4.2 million, up 9%.", sources: ["€4,213,870"] };
  const { figures } = callTool(call, "check_text");
  assert.deepEqual(figures.map((one) => one.status), ["ok", "missing"]);
  assert.throws(() => callTool(call, "find_amounts"), TypeError);
  assert.throws(() => callTool(call, "other"), TypeError);
  assert.equal(callTool({ text: "2,871", header: "(US$ in millions)" }).value, "2871000000");
  assert.throws(() => callTool({ text: 5 }), TypeError);
});

test("every way to load it gives the same", async () => {
  const require = createRequire(import.meta.url);
  const dist = new URL("../dist/", import.meta.url);
  const wanted = String(parseAmount("US$2.5bn"));
  for (const name of ["./node.cjs", "./inline.cjs"]) {
    const loaded = require(new URL(name, dist).pathname.replace(/^\/([A-Z]:)/, "$1"));
    assert.equal(String(loaded.parseAmount("US$2.5bn")), wanted, name);
  }
  assert.equal(String((await import(new URL("inline.js", dist))).parseAmount("US$2.5bn")), wanted);
  const slim = await import("amount-wrangler/slim");
  assert.throws(() => slim.parseAmount("5"), /init\(\)/);
  await slim.init(readFileSync(new URL("amount-wrangler.wasm", dist)));
  assert.equal(String(slim.parseAmount("US$2.5bn")), wanted);
  const package_ = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));
  assert.equal(version(), package_.version);
});

test("takes half a surrogate pair in any place", () => {
  assert.equal(parseAmount("5", { scale: "US$ million", label: "Sales \ud83d" }).value, "5000000");
  // Written out with a backslash it is plain text, and stays.
  assert.throws(() => parseAmount("5", { scale: "\\ud83d" }), (e) => e.message.includes("\\ud83d"));
  assert.equal(readColumn(["\ud83d", "5"], { name: "\ud83d" }).unread, 1);
});
