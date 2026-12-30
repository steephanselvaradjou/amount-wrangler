// What a call must not get away with, since the answer would be another without a word.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { build } from "esbuild";

import {
  agrees, Amount, callTool, checkText, chooseUnit, detectScale, diagnose, findAgreeing, findAmounts, formatAmount,
  formatHeader, MismatchError, parseAmount, RangeNotSupported, readColumn, total,
} from "../dist/node.js";

const scale = "(US$ in millions)";

test("an option that is not known, or of another type, is an error", () => {
  const euro = parseAmount("€5m");
  for (const call of [
    () => parseAmount("1,234", { decimal_mark: "," }),
    () => parseAmount("6.08", { header: scale }),
    () => parseAmount("6.08", { scale, label: 5 }),
    () => parseAmount("6.08", { scale: 6 }),
    () => parseAmount("6.08", scale),
    () => parseAmount("$5", { defaultCurrency: ["USD"] }),
    () => findAmounts("$5", { label: "Tax" }),
    () => readColumn(["391,035"], { header: scale }),
    () => readColumn(["391,035"], { scale, labels: [7] }),
    () => agrees("€1 billion", "€1.343 billion", { max_error: "0.05" }),
    () => findAgreeing("€1 billion", ["€1.343 billion"], { tolerance: 1 }),
    () => total([euro], { Strict: true }),
    () => euro.add(euro, { strict: 1 }),
    () => Amount.of(5, { basis: "net" }),
    () => Amount.of(5, "EUR", { base: "net" }),
    () => formatAmount(euro, { unit: 5 }),
    () => formatAmount(euro, { symbol: true }),
    () => formatAmount(euro, { decimals: 2 }),
    () => formatHeader("M", 5),
    () => chooseUnit([5e9], { by: "middel" }),
    () => chooseUnit([5e9], { names: "long" }),
  ]) {
    assert.throws(call, TypeError, String(call));
  }
  assert.equal(parseAmount("5", { scale: null, label: undefined }).value, "5");
  assert.equal(parseAmount("5", null).value, "5");
  assert.equal(findAmounts("$5", { label: undefined }).length, 1);
});

test("a value of another type is an error in words", () => {
  assert.throws(() => parseAmount("$5m").to(5), /to reads text, not number/);
  assert.throws(() => formatHeader(5), /formatHeader reads text, not number/);
  assert.throws(() => parseAmount("$5m").add("€5"), /takes an Amount/);
  assert.throws(() => formatAmount("€5m"), /takes an Amount/);
  for (const call of [() => readColumn("$5m"), () => findAgreeing("€5", "€5"), () => total("€5"), () => chooseUnit("55")]) {
    assert.throws(call, /is a list, not a text/);
  }
});

test("a range is one however close its ends are", () => {
  const range = parseAmount("€12,345,678,901,234,567.10 to €12,345,678,901,234,567.90");
  assert.equal(range.isRange, true);
  assert.throws(() => range.value, RangeNotSupported);
  assert.deepEqual(readColumn([range.text]).values(), [null]);
  assert.throws(() => new Amount({ low: "9007199254740992", high: "9007199254740993" }).value, RangeNotSupported);
  assert.equal(new Amount({ low: "5", high: "5.00" }).isRange, false);
});

test("nothing in an amount can be changed, and none is made unchecked", () => {
  const dollars = parseAmount("$5m");
  assert.throws(() => { dollars.currencyOptions.length = 0; }, TypeError);
  assert.throws(() => { dollars.notes[0].code = "other"; }, TypeError);
  assert.throws(() => dollars.notes.pop(), TypeError);
  assert.throws(() => new Amount({ low: "9", high: "5", string: "x", isRange: false }), TypeError);
  assert.throws(() => new Amount({ low: "5", high: "5", string: "x", currency: "zz" }), TypeError);
  assert.equal(Amount.name, "Amount");
  assert.deepEqual(new Amount(JSON.parse(JSON.stringify(dollars))), dollars);
});

test("an amount is written in the same way each time, however it was made", () => {
  for (const text of ["€5.2 million", "$5m", "5-7%", "~£3bn", "5"]) {
    const amount = parseAmount(text);
    const again = new Amount(JSON.parse(JSON.stringify(amount)));
    assert.equal(String(again), String(amount));
    assert.equal(String(amount), String(amount));
    assert.equal(String(parseAmount(String(amount))), String(amount));
  }
});

test("a reading has the notes of its amount, or its own", () => {
  const read = diagnose("$5m");
  assert.deepEqual(read.notes, read.amount.notes);
  assert.equal(read.notes[0].code, "open_currency");
  assert.deepEqual(diagnose("€5m").notes, []);
  assert.deepEqual(diagnose("nothing").notes, []);
  assert.deepEqual(Object.keys(read), ["text", "status", "amount", "reason", "readings", "notes"]);
});

test("sources are not those of the check before", () => {
  const text = "Sales were €5 million.";
  const status = (sources) => checkText(text, sources)[0].status;
  assert.deepEqual([["€5m"], ["€6m"], [], ["€6m", "€5m"], ["€5m"]].map(status), ["ok", "missing", "missing", "ok", "ok"]);
  assert.throws(() => checkText(text, [{ low: "9", high: "5" }]), TypeError);
  assert.equal(status(["€5m"]), "ok");
  const places = (sources) => findAgreeing("€5m", sources).map((found) => found.index);
  assert.deepEqual([["€6m", "€5m"], ["€5m", "€6m"], ["€5m"]].map(places), [[1], [0], [0]]);
  assert.equal(status(["€5m"]), "ok");
});

test("settings are not those of the call before", () => {
  const value = (options) => parseAmount("5", options).value;
  const millions = detectScale("(€ in millions)");
  assert.equal(value({ scale: millions }), "5000000");
  assert.equal(value({ scale: millions, label: "Revenue" }), "5000000");
  assert.equal(value({ scale: "(€ in thousands)" }), "5000");
  assert.equal(value({}), "5");
  assert.equal(value({ scale: millions }), "5000000");
  assert.throws(() => { millions.places = 3; }, TypeError);
  const own = { places: 3, currency: "EUR" };
  assert.equal(value({ scale: own }), "5000");
  own.places = 6;
  assert.equal(value({ scale: own }), "5000000");
});

test("comparing does not assume a currency by itself", () => {
  const [euro, plain] = [parseAmount("€5"), parseAmount("5")];
  assert.throws(() => euro.compare(plain), MismatchError);
  assert.equal(euro.compare(plain, { strict: false }), 0);
  assert.equal(euro.compare(parseAmount("€6")), -1);
  assert.throws(() => readColumn(["€5", "6"], { strict: true }).values(), MismatchError);
  assert.deepEqual(readColumn(["€5", "6"]).values(), ["5", "6"]);
});

test("numbers in a column", () => {
  const column = readColumn([1e-7, 1e21, 5, 2 ** 53, null, 12n ** 20n, -2.5]);
  assert.deepEqual(column.values(), ["0.0000001", null, "5", null, null, String(12n ** 20n), "-2.5"]);
  assert.deepEqual(column.issues.map((i) => [i.row, i.status]), [[1, "refused"], [3, "refused"]]);
  assert.deepEqual([column.blank, column.unread], [1, 2]);
});

test("the unit is chosen from exact sizes", () => {
  assert.equal(chooseUnit([parseAmount("₹5 crore"), parseAmount("₹1 lakh")]), "Cr");
  assert.equal(chooseUnit([parseAmount("₹5 crore"), 5]), "M");
  assert.equal(chooseUnit([]), "one");
  assert.throws(() => chooseUnit([parseAmount("5%")]), MismatchError);
});

test("long headers are not kept", () => {
  const before = process.memoryUsage().rss;
  for (let i = 0; i < 300; i++) {
    assert.throws(() => parseAmount("5", { scale: `${i}${"x".repeat(1_000_000)}` }));
  }
  assert.ok(process.memoryUsage().rss - before < 200e6);
  assert.equal(parseAmount("US$5m").value, "5000000");
});

test("the tool names what is wrong", () => {
  assert.throws(() => callTool({ text: "5", decimalMark: "," }), TypeError);
});

test("a program that is packed for Node.js", async () => {
  const place = mkdtempSync(join(tmpdir(), "amount-wrangler-"));
  const pack = async (entry) => {
    const outfile = join(place, `${entry}.mjs`);
    const source = fileURLToPath(new URL(`../dist/${entry}.js`, import.meta.url)).replaceAll("\\", "/");
    const contents = `import { parseAmount } from "${source}"; console.log(parseAmount("US$2.5bn").value);`;
    const stdin = { contents, resolveDir: place };
    await build({ stdin, outfile, bundle: true, platform: "node", format: "esm", logLevel: "error" });
    return execFileSync(process.execPath, [outfile], { encoding: "utf8", stdio: "pipe" }).trim();
  };
  try {
    assert.equal(await pack("inline"), "2500000000");
    await assert.rejects(pack("node"), /amount-wrangler\/inline/);
  } finally {
    rmSync(place, { recursive: true });
  }
});

test("a sign, a limit and a column that were read wrongly without a word", () => {
  const [found] = findAmounts("EBITDA was negative €5 million.");
  assert.equal(found.amount.low, "-5000000");
  assert.deepEqual(found.amount.notes.map((n) => n.code), ["minus_in_words"]);
  assert.equal(findAmounts("£5m at most")[0].limit, "at most");
  assert.throws(() => readColumn(["12.5"], { scale, name: "Shares outstanding" }));
  assert.equal(readColumn(["12.5"], { scale, name: "Europe" }).amounts[0].confidence, 0.8);
  assert.equal(parseAmount("$5", { defaultCurrency: "CLP" }).currency, "CLP");
});
