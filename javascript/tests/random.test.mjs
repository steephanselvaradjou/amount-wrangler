// What has to hold for every amount and every text, tried on random ones.
import assert from "node:assert/strict";
import { test } from "node:test";

import * as aw from "amount-wrangler";
import * as fc from "fast-check";

const PARTS = [
  "$", "US$", "€", "£", "₹", "¥", "Rs.", "USD", "TEUR", "Mio.", "R$", "5", "1.234", "1,234", "1,00,000", "50",
  ".", ",", "-", "–", "(", ")", "~", "%", "bps", "million", "bn", "k", "m", "crore", "Cr", "lakh", " ", " to ",
  " and ", "over ", "net", "per share", "in ", "'000", "²", "İ", "\u00a0", "😀", "\ud83d",
];
const parts = fc.array(fc.constantFrom(...PARTS), { maxLength: 9 }).map((p) => p.join(""));
const text = fc.oneof(parts, fc.string({ unit: "binary" }));
const number = fc.tuple(fc.bigInt({ min: -(10n ** 18n), max: 10n ** 18n }), fc.integer({ min: 0, max: 3 }))
  .map(([n, places]) => {
    const digits = `${n < 0n ? -n : n}`.padStart(places + 1, "0");
    const point = digits.length - places;
    return `${n < 0n ? "-" : ""}${digits.slice(0, point)}${places ? `.${digits.slice(point)}` : ""}`;
  });
const money = fc.tuple(number, fc.constantFrom("USD", "EUR", "GBP", "JPY", "INR"));
const always = async (...property) => fc.assert(fc.property(...property), { numRuns: 300 });

test("what is written reads back the same", async () => {
  await always(money, fc.constantFrom("indian", "international"), ([n, currency], style) => {
    const amount = aw.Amount.of(n, currency);
    assert.ok(aw.parseAmount(aw.formatAmount(amount, { style })).equals(amount));
  });
});

test("adding is exact in any order", async () => {
  await always(number, number, number, (a, b, c) => {
    const [x, y, z] = [a, b, c].map((n) => aw.Amount.of(n, "USD"));
    assert.ok(x.add(y).add(z).equals(z.add(y).add(x)));
    assert.ok(x.add(y).subtract(y).equals(x));
  });
});

test("any text gives an answer or a reason", async () => {
  await always(text, text, text, (given, scale, label) => {
    for (const options of [{}, { scale, label }]) {
      try {
        aw.parseAmount(given, options);
      } catch (e) {
        assert.ok(e instanceof aw.AmountError && e.message && e.code, String(e));
      }
    }
  });
});

test("what is found is where it says", async () => {
  await always(fc.array(text, { minLength: 1, maxLength: 4 }), (texts) => {
    const all = texts.join(" ");
    let end = 0;
    for (const found of aw.findAmounts(all)) {
      assert.ok(end <= found.start && found.start < found.end);
      assert.equal(all.slice(found.start, found.end), found.text);
      end = found.end;
    }
  });
});
