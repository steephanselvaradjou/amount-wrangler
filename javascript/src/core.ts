/** The way to the Rust core, which is loaded the first time that something is asked. */

import { AmountError, errorFrom } from "./errors.ts";
import * as wasm from "./wasm/amount_wrangler_wasm.js";

let ready = false;
let load: (() => WebAssembly.Module) | undefined;

/** Say how the core is loaded when it is needed. */
export function loadWith(loader: () => WebAssembly.Module): void {
  load = loader;
}

/** Start the core from its compiled module. */
export function start(module: WebAssembly.Module): void {
  if (!ready) {
    wasm.initSync({ module });
    ready = true;
  }
}

function needed(): void {
  if (ready) return;
  if (!load) {
    throw new Error("amount-wrangler/slim is not loaded yet: await init() before the first call");
  }
  start(load());
}

/** As JSON. Half a surrogate pair, which Rust's text cannot hold, is one "\ufffd", as in the text itself. */
function json(given: object): string {
  const text = JSON.stringify(given);
  if (!text.includes("\\ud")) return text;
  return text.replace(/\\(?:\\|ud[89a-f][\da-f]{2})/g, (found) => (found === "\\\\" ? found : "\ufffd"));
}

export function ask<T>(question: string, text = "", given?: object): T {
  needed();
  const answer = JSON.parse(wasm.ask(question, text, given ? json(given) : ""));
  if (answer !== null && typeof answer === "object" && "error" in answer && answer.error?.code) {
    throw errorFrom(answer.error);
  }
  return answer as T;
}

export function version(): string {
  needed();
  return wasm.version();
}

export { AmountError };
