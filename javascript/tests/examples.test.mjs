// The examples say what their comments promise.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const run = (name) =>
  execFileSync(process.execPath, [fileURLToPath(new URL(`../examples/${name}`, import.meta.url))], { encoding: "utf8" });

test("a table", () => {
  const said = run("table.mjs");
  assert.match(said, /^Net sales: US\$391\.035 billion$/m);
  assert.match(said, /^Diluted earnings per share: US\$6\.08$/m);
  assert.match(said, /^Other income: nothing$/m);
  assert.match(said, /^look at "Inventories": /m);
});

test("a summary", () => {
  assert.deepEqual(run("check-summary.mjs").trim().split("\n"), [
    "12.5% | ok", "US$1.34 billion | ok", "8.1% | missing | missing", "US$20 million | unclear | other_sign",
  ]);
});
