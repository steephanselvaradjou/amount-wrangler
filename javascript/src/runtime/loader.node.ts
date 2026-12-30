/** For Node.js, Deno and Bun: the core is read from the file beside this one. */

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { loadWith } from "../core.ts";

loadWith(() => {
  let bytes: Uint8Array;
  try {
    bytes = readFileSync(fileURLToPath(new URL("./amount-wrangler.wasm", import.meta.url)));
  } catch (cause) {
    throw new Error(
      "amount-wrangler.wasm is not beside this script, as when a bundler has packed it: import " +
        '"amount-wrangler/inline", which has it inside, or leave amount-wrangler out of the bundle',
      { cause },
    );
  }
  return new WebAssembly.Module(bytes as BufferSource);
});

export * from "../index.ts";
