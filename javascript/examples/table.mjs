// Read a column of a table under its header, and see which cells to look at.
//
//     node examples/table.mjs
import { readColumn } from "amount-wrangler";

const rows = [
  ["Net sales", "391,035"],
  ["Operating expenses", "(57,467)"],
  ["Other income", "-"],
  ["Diluted earnings per share", "6.08"],
  ["Tax rate", "24.1%"],
  ["Inventories", "7,2.86"],
];
const column = readColumn(rows.map(([, cell]) => cell), {
  scale: "(US$ in millions, except per share data)",
  labels: rows.map(([name]) => name),
});

column.amounts.forEach((amount, i) => console.log(`${rows[i][0]}: ${amount ?? "nothing"}`));
for (const issue of column.issues) console.log(`look at "${rows[issue.row][0]}": ${issue.reason}`);
for (const note of column.notes) console.log(`note: ${note.text}`);
