// The answers that every language is held to: see tests/fixtures/README.md.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import * as aw from "amount-wrangler";

import { answer, attempt } from "./answers.mjs";

const lines = (name) => readFileSync(new URL(`../../tests/fixtures/${name}`, import.meta.url), "utf8");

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
