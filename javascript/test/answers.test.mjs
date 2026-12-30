// The answers that every language is held to: see cases/README.md.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import * as aw from "amount-wrangler";

const lines = (name) => readFileSync(new URL(`../../cases/${name}`, import.meta.url), "utf8");

const words = (notes) => notes.map((n) => n.text);
const amount = (a) => a && [
  a.low, a.high, a.kind === "percent", a.currency, a.currencyOptions, a.basis, a.approximate, a.quantum,
  a.confidence, words(a.notes),
];
const kinds = {
  not_an_amount: "refused", currency_mismatch: "currency", basis_mismatch: "basis", kind_mismatch: "kind",
  range_not_supported: "range", too_far_apart: "setting",
};
function error(e) {
  if (e instanceof aw.AmbiguousAmount) return ["unclear", e.readings];
  if (e instanceof aw.AmountError) return [kinds[e.code]];
  if (e instanceof TypeError) return ["setting"];
  throw e;
}
const attempt = (run) => {
  try {
    return run();
  } catch (e) {
    return { error: error(e) };
  }
};
/** The places are counted in characters there, and as JavaScript does here. */
const places = (text, f) => [f.start, f.end].map((at) => [...text.slice(0, at)].length);

function answer(q) {
  const options = {
    scale: q.scale, label: q.label, defaultCurrency: q.default_currency, decimalMark: q.decimal_mark,
    cr: q.cr, basis: q.basis,
  };
  switch (q.ask) {
    case "parse":
      return amount(aw.parseAmount(q.text, options));
    case "header": {
      const s = aw.detectScale(q.text);
      return s && [s.places, s.currency, s.currencyOptions, s.exceptions];
    }
    case "find":
      return aw.findAmounts(q.text, { ...options, plainNumbers: q.plain }).map((f) => {
        assert.equal(q.text.slice(f.start, f.end), f.text);
        return [places(q.text, f), f.text, f.limit, [f.reading.status, amount(f.amount), f.reading.readings]];
      });
    case "check":
      return aw.checkText(q.text, q.sources, options)
        .map((c) => [places(q.text, c.found), c.status, c.sources, words(c.notes)]);
    case "agree": {
      const a = aw.agrees(q.text, q.source, q.max_error ? { maxError: q.max_error } : {});
      return [a.how, a.error, words(a.notes)];
    }
    case "add":
      return amount(aw.parseAmount(q.text).add(aw.parseAmount(q.source)));
    case "write": {
      const { style, digits, unit, symbol, unit_name, rounded_mark, step_down } = q.settings;
      const all = { style, digits, unit, symbol, unitName: unit_name, roundedMark: rounded_mark, stepDown: step_down };
      const said = Object.fromEntries(Object.entries(all).filter(([, v]) => v !== undefined));
      return aw.formatAmount(aw.Amount.of(q.text, q.currency), said);
    }
    case "write again":
      return String(aw.parseAmount(q.text));
    case "column": {
      const c = aw.readColumn(q.cells, { scale: q.header, name: q.name, labels: q.labels ?? undefined });
      const shared = attempt(() => {
        c.values();
        return c.currency();
      });
      const expected = q.answer.shared;
      if (Array.isArray(expected) && !shared?.error) {
        assert.equal(shared, expected.length === 1 ? expected[0] : null);
      }
      return {
        amounts: c.amounts.map(amount), issues: c.issues.map((i) => [i.row, i.status, i.reason]),
        notes: words(c.notes), blank: c.blank, unread: c.unread, places: c.scale && c.scale.places,
        shared: shared?.error ?? expected,
      };
    }
    case "choose":
      return aw.chooseUnit(q.values, { by: q.by, names: q.names, ...(q.style && { style: q.style }) });
    case "tool":
      try {
        return aw.callTool(q.arguments);
      } catch (e) {
        return { wrong: e.message };
      }
    default:
      return undefined;
  }
}

test("gives the answers that all languages share", () => {
  let count = 0;
  for (const line of lines("answers.jsonl").split("\n").filter(Boolean)) {
    const q = JSON.parse(line);
    if (q.ask === "cli") continue; // there is no command line here
    const given = attempt(() => answer(q));
    assert.deepEqual(JSON.parse(JSON.stringify(given)), q.answer, JSON.stringify(q).slice(0, 400));
    count += 1;
  }
  assert.ok(count > 3900, `${count}`);
});

test("writes the shared cases", () => {
  for (const c of JSON.parse(lines("format.json"))) {
    assert.equal(answer({ ask: "write", text: c.value, currency: c.currency, settings: c.settings }), c.expect);
  }
  for (const c of JSON.parse(lines("choose_unit.json"))) {
    assert.equal(aw.chooseUnit(c.values, { style: c.style, by: c.by }), c.expect);
  }
});
