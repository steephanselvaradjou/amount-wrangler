// Times one of the jobs that benchmarks/languages.py makes up.
import { readFileSync } from "node:fs";
import { argv } from "node:process";

import * as aw from "amount-wrangler";

const [, , path, name] = argv;
const given = JSON.parse(readFileSync(path, "utf8"))[name];

const quiet = (run) => {
  try {
    run();
  } catch (e) {
    if (!(e instanceof aw.AmountError)) throw e;
  }
};

function work(job) {
  const [kind] = job;
  const data = job.at(-1);
  switch (kind) {
    case "read":
      return () => data.forEach((text) => quiet(() => aw.parseAmount(text)));
    case "cells":
      return () => data.forEach(([cell, label]) => quiet(() => aw.parseAmount(cell, { scale: job[1], label })));
    case "headers":
      return () => data.forEach((text) => quiet(() => aw.detectScale(text)));
    case "find":
      return () => data.forEach((text) => aw.findAmounts(text));
    case "check": {
      const sources = data.map((text) => aw.parseAmount(text));
      return () => job[1].forEach((text) => aw.checkText(text, sources));
    }
    default: {
      const amounts = data.map((text) => aw.parseAmount(text));
      return () => amounts.forEach((a, i) => {
        if (kind === "write") aw.formatAmount(a, { digits: 1 });
        else aw.agrees(a, amounts.at(i - 1));
      });
    }
  }
}

/** New names for the rows, if they all differ: the package remembers those it has read. */
function renamed(job, turn) {
  if (job[0] !== "cells" || new Set(job[2].map(([, label]) => label)).size < 1500) return job;
  return [job[0], job[1], job[2].map(([cell, label]) => [cell, `${label} x${turn}`])];
}

function timed(run) {
  const start = performance.now();
  run();
  return (performance.now() - start) / 1000;
}

const first = timed(work(given));
let best = first;
const enough = performance.now() + 300;
for (let turn = 1; performance.now() < enough; turn += 1) best = Math.min(best, timed(work(renamed(given, turn))));
console.log(JSON.stringify([first, best]));
