// Questions of scripts/compare.py, asked through the public functions of this package.
import assert from "node:assert/strict";
import { argv, stdin } from "node:process";
import { text as textOf } from "node:stream/consumers";
import { fileURLToPath } from "node:url";

import * as aw from "amount-wrangler";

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
export const attempt = (run) => {
  try {
    return run();
  } catch (e) {
    return { error: error(e) };
  }
};
/** The places are counted in characters there, and as JavaScript does here. */
const places = (text, f) => [f.start, f.end].map((at) => [...text.slice(0, at)].length);

/** The answer to one question of scripts/compare.py, as `tests/fixtures/answers.jsonl` has it. */
export function answer(q) {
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

// As a program: questions as lines of JSON on standard input, answers on standard output.
if (argv[1] === fileURLToPath(import.meta.url)) {
  // readFileSync(0) fails on Linux when the questions come later than the program starts.
  for (const line of (await textOf(stdin)).split("\n").filter(Boolean)) {
    const q = JSON.parse(line);
    console.log(JSON.stringify(attempt(() => answer(q))));
  }
}
