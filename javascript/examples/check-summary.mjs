// Check a text that a person or a language model wrote against the data it was written from.
//
//     node examples/check-summary.mjs
import { checkText } from "amount-wrangler";

const data = ["US$1,343.1 million", "12.5%", "-US$20 million"];
const summary = "Sales rose 12.5% to US$1.34 billion, and costs fell 8.1%. The loss was US$20 million.";

for (const { found, status, notes } of checkText(summary, data)) {
  console.log([found.text, status, ...notes.map((note) => note.code)].join(" | "));
}
