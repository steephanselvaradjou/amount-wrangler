// Runs the examples of README.md. A line `expression;   // "value"` has to give that value.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import * as aw from "amount-wrangler";

const readme = readFileSync(new URL("../README.md", import.meta.url), "utf8");
const examples = [...readme.matchAll(/```ts\n(.*?)```/gs)].map((m) => m[1]).filter((code) => !code.includes("/slim"));

test("the README's examples give what they say", () => {
  let checked = 0;
  for (const code of examples) {
    const lines = code.split("\n").filter((line) => !line.startsWith("import "));
    const body = lines.map((line) => {
      const said = /^(.*?);\s+\/\/ (throws (\w+)|(["[].*?))(?:: .*)?$/.exec(line);
      if (!said) return line;
      checked += 1;
      const expression = said[1];
      if (said[3]) return `assert.throws(() => ${expression}, { name: ${JSON.stringify(said[3])} });`;
      return `assert.deepEqual(${expression}, ${said[4]}, ${JSON.stringify(expression)});`;
    });
    new Function("assert", ...Object.keys(aw), body.join("\n"))(assert, ...Object.values(aw));
  }
  assert.ok(checked >= 11, `${checked}`);
});
