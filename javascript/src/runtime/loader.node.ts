/** For Node.js, Deno and Bun: the core is read from the file beside this one. */

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { loadWith } from "../core.ts";

loadWith(() => {
  const file = fileURLToPath(new URL("./amount-wrangler.wasm", import.meta.url));
  return new WebAssembly.Module(readFileSync(file));
});

export * from "../index.ts";
