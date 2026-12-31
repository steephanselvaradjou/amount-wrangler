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
export function json(given: object): string {
  const text = JSON.stringify(given);
  if (!text.includes("\\ud")) return text;
  return text.replace(/\\(?:\\|ud[89a-f][\da-f]{2})/g, (found) => (found === "\\\\" ? found : "\ufffd"));
}

/** `given` is what goes with the question, or that as JSON. */
export function ask<T>(question: string, text = "", given: object | string = ""): T {
  needed();
  const answer = JSON.parse(wasm.ask(question, text, typeof given === "string" ? given : json(given)));
  if (answer !== null && typeof answer === "object" && "error" in answer && answer.error?.code) {
    throw errorFrom(answer.error);
  }
  return answer as T;
}

export function text(value: unknown, name: string): string {
  if (typeof value === "string") return value;
  throw new TypeError(`${name} reads text, not ${value === null ? "null" : typeof value}`);
}

const FLAGS = new Set(["strict", "plainNumbers", "unitName", "roundedMark", "stepDown"]);

/**
 * The options that were given, without those that are null. One with a name that `name` does not
 * know is an error, since to leave it out could change the answer: `decimal_mark`.
 */
export function options<T extends object>(given: T | null | undefined, known: readonly (keyof T)[], name: string): T {
  if (given === null || given === undefined) return {} as T;
  if (typeof given !== "object") throw new TypeError(`${name} takes its options as an object, not ${typeof given}`);
  const said = {} as T;
  for (const key of Object.keys(given) as (keyof T & string)[]) {
    const value = given[key];
    if (value === undefined || value === null) continue;
    if (!known.includes(key)) {
      throw new TypeError(`${name} has no option ${JSON.stringify(key)}: it has ${known.join(", ")}`);
    }
    if (FLAGS.has(key) && typeof value !== "boolean") throw new TypeError(`${key} must be true or false`);
    said[key] = value;
  }
  return said;
}

export function version(): string {
  needed();
  return wasm.version();
}

export { AmountError };
