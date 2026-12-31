import {
  Amount, type AmountData, amountRead, given, listed, type Note, numeral, type Numeric, type ReadAmount, type StrictOption,
} from "./amount.ts";
import { ask, json, options as known, text, version as coreVersion } from "./core.ts";
import { errorFrom } from "./errors.ts";

export { Amount } from "./amount.ts";
export type { AmountData, Basis, Kind, Note, Numeric, StrictOption } from "./amount.ts";
export { AmbiguousAmount, AmountError, MismatchError, NotAnAmount, RangeNotSupported } from "./errors.ts";
export type { ErrorCode } from "./errors.ts";

/** What a table header says about the numbers under it: `(US$ in millions)`. */
export interface Scale {
  /** The power of ten: 6 for million. */
  readonly places: number;
  readonly currency?: string | null;
  readonly currencyOptions?: readonly string[];
  /** What the header leaves out, as written: `["per share data"]`. */
  readonly exceptions?: readonly string[];
  readonly text?: string;
}

/** What is known about a text beside the text itself. */
export interface ReadOptions {
  /** The table header it stands under, as text or from `detectScale`. */
  scale?: string | Scale | null;
  /** The row's name, for headers with exceptions such as "except per share data". */
  label?: string | null;
  /** Whether the amount is gross or net, when you know it. */
  basis?: "gross" | "net" | null;
  /** The currency when none is written, or when the mark (`$`, `¥`, `Rs`) could be it. */
  defaultCurrency?: string | null;
  /** Settles `1.234` and `12,50`. */
  decimalMark?: "." | "," | null;
  /** Settles a `Cr` that could be crore or credit. */
  cr?: "crore" | "credit" | null;
}

export type Status = "ok" | "assumed" | "unclear" | "refused";

/** What was read, or why nothing was. */
export interface Diagnostic {
  readonly text: string;
  /** "assumed" was read, but see the notes. */
  readonly status: Status;
  readonly amount: Amount | null;
  readonly reason: string;
  /** For "unclear": what it could mean. */
  readonly readings: readonly string[];
  readonly notes: readonly Note[];
}

/** One amount in a text: `text.slice(start, end)` is how it was written. */
export interface Found {
  readonly text: string;
  readonly start: number;
  readonly end: number;
  readonly amount: Amount | null;
  /** What `diagnose` says about it: the amount, or why it has none. */
  readonly reading: Diagnostic;
  /** The word that makes it a limit, as in "over 5 million", or "". */
  readonly limit: string;
}

/** What the core gives, in the order of `Reading` in crates/amount-wrangler-wasm/src/values.rs. */
type RawDiagnostic = readonly [
  status: Status,
  amount: ReadAmount | null,
  reason: string,
  readings: readonly string[],
  /** Null if they are those of the amount. */
  notes: readonly Note[] | null,
  /** Null if it is that of what was found. */
  text: string | null,
];

const TEXT = ["scale", "defaultCurrency", "decimalMark", "cr"] as const;
const READ = [...TEXT, "label", "basis"] as const;

/** The options, or nothing if there are none, which is the fastest way to ask. */
function some(options: object): object | undefined {
  return Object.keys(options).length ? options : undefined;
}

/** The options of the last call, and those as JSON: the cells of a table mostly have the same. */
let last: ReadOptions = {};
let lastWritten = "";
/** What `detectScale` gave, which does not change. */
const scales = new WeakSet<object>();

function settings(options: ReadOptions | undefined, name: string): string {
  if (!options) return "";
  const said = known(options, READ, name);
  const { scale } = said;
  if (typeof scale === "object" && !scales.has(scale as object)) return json(said);
  if (!READ.every((key) => said[key] === last[key])) {
    lastWritten = Object.keys(said).length ? json(said) : "";
    last = said;
  }
  return lastWritten;
}

/** The items of a list. Text is a list of letters, which nobody means. */
function list<T>(items: Iterable<T>, name: string): T[] {
  if (typeof items === "string") throw new TypeError(`${name} is a list, not a text`);
  return [...items];
}

function amountOf(amount: Amount | AmountData | string): Amount {
  if (typeof amount === "string") return parseAmount(amount);
  return amount instanceof Amount ? amount : new Amount(amount);
}

/**
 * Read one amount, exactly.
 *
 * Throws `AmbiguousAmount` when the text has two readings, `NotAnAmount` when it has none, and
 * `MismatchError` when it contradicts its header.
 *
 * ```ts
 * parseAmount("US$2.5bn").value                                   // "2500000000"
 * parseAmount("391,035", { scale: "(US$ in millions)" }).value    // "391035000000"
 * ```
 */
export function parseAmount(amount: string, options?: ReadOptions): Amount {
  return amountRead(ask("parse", text(amount, "parseAmount"), settings(options, "parseAmount")));
}

/** `parseAmount`, explaining itself instead of throwing on the text. */
export function diagnose(amount: string, options?: ReadOptions): Diagnostic {
  return diagnostic(ask("diagnose", text(amount, "diagnose"), settings(options, "diagnose")));
}

function diagnostic(raw: RawDiagnostic, around = ""): Diagnostic {
  const [status, read, reason, readings, notes] = raw;
  const text = raw[5] ?? around;
  const amount = read && amountRead(read, text);
  return { text, status, amount, reason, readings, notes: notes ?? amount?.notes ?? [] };
}

/**
 * The scale and currency that a header states, or null if it states neither.
 *
 * Throws `AmbiguousAmount` if it states two that disagree, or one that may not be a scale.
 */
export function detectScale(header: string): Required<Scale> | null {
  const scale = ask<Required<Scale> | null>("scale", text(header, "detectScale"));
  if (scale) {
    Object.freeze(scale.currencyOptions);
    Object.freeze(scale.exceptions);
    scales.add(Object.freeze(scale));
  }
  return scale;
}

export interface FindOptions extends Omit<ReadOptions, "label"> {
  /** Plain numbers too, the numbers of dates among them. */
  plainNumbers?: boolean;
}

/**
 * Every amount in a text, in order: its place, and what it says or why that is unclear.
 *
 * An amount is a number with a currency, a scale or a percent sign. `scale` is the unit of a text
 * that states it once, as in "(dollars in millions)", and then writes `$510`.
 */
export function findAmounts(longText: string, options?: FindOptions): Found[] {
  const said = known(options, [...TEXT, "basis", "plainNumbers"], "findAmounts");
  return ask<RawFound[]>("find", text(longText, "findAmounts"), some(said)).map(found);
}

type RawFound = Omit<Found, "amount" | "reading"> & { reading: RawDiagnostic };

function found(raw: RawFound): Found {
  const reading = diagnostic(raw.reading, raw.text);
  return { ...raw, reading, amount: reading.amount };
}

/** One figure of a text, and whether a source has it. */
export interface Checked {
  readonly found: Found;
  /** "missing": no source has it. "unclear": it cannot be read, or its source says it otherwise. */
  readonly status: "ok" | "assumed" | "missing" | "unclear";
  /** Whether a source has it: "ok" or "assumed". */
  readonly supported: boolean;
  /** The places in `sources` of those that have it, the best one first. */
  readonly sources: readonly number[];
  readonly notes: readonly Note[];
}

export interface AgreeOptions extends StrictOption {
  /** How far off rounding may be, as a share: `"0.05"` is 5%. */
  maxError?: Numeric;
}

export interface CheckOptions extends Omit<ReadOptions, "label" | "basis">, AgreeOptions {}

/**
 * Every amount and percentage in a text, and whether one of the sources has it.
 *
 * For a text that somebody, or a language model, wrote from data: a figure that no source has was
 * made up, worked out, or copied wrongly.
 */
export function checkText(
  longText: string, sources: Iterable<Amount | AmountData | Found | string>, options: CheckOptions = {},
): Checked[] {
  const { strict, maxError, ...settings } = known(options, [...TEXT, "strict", "maxError"], "checkText");
  const places: number[] = [];
  const amounts: Amount[] = [];
  let place = 0;
  for (const source of list(sources, "sources")) {
    const amount = typeof source === "string"
      ? parseAmount(source, { defaultCurrency: settings.defaultCurrency ?? null })
      : "reading" in source ? source.amount : amountOf(source);
    if (amount) {
      places.push(place);
      amounts.push(amount);
    }
    place += 1;
  }
  handOver(amounts);
  const asked = { settings: some(settings) ?? null, strict, maxError: limit(maxError) };
  type RawChecked = Omit<Checked, "found" | "supported"> & { found: RawFound };
  return ask<RawChecked[]>("check", text(longText, "checkText"), asked).map((raw) => ({
    ...raw,
    found: found(raw.found),
    supported: raw.status === "ok" || raw.status === "assumed",
    sources: raw.sources.map((i) => places[i] as number),
  }));
}

/** The sources that the core has, as JSON. */
let handed = "[]";

function handOver(sources: readonly Amount[]): void {
  const written = listed(sources);
  if (written === handed) return;
  ask("sources", "", written);
  handed = written;
}

function limit(maxError: Numeric | null | undefined): string | undefined {
  return maxError === undefined || maxError === null ? undefined : numeral(maxError, "maxError");
}

/** The answer of `agrees`. */
export interface Agreement {
  readonly agrees: boolean;
  /** How they agree, or what differs. */
  readonly how:
    | "exact" | "rounded" | "more digits" | "value" | "currency" | "basis" | "kind" | "range"
    | "too coarse";
  /** How far the written amount is from the source, as a share of the source, or null. */
  readonly error: string | null;
  readonly notes: readonly Note[];
}

/**
 * Whether `written` is `source`, or `source` rounded to the digits that were written.
 *
 * It works one way: a written amount with more digits than its source does not agree.
 */
export function agrees(
  written: Amount | AmountData | string, source: Amount | AmountData | string, options: AgreeOptions = {},
): Agreement {
  return agreements(written, [source], options, "agrees")[0] as Agreement;
}

/** The place in `sources` of each one that `written` agrees with, and how it does. */
export function findAgreeing(
  written: Amount | AmountData | string, sources: Iterable<Amount | AmountData | string>, options: AgreeOptions = {},
): { index: number; agreement: Agreement }[] {
  return agreements(written, list(sources, "sources"), options, "findAgreeing")
    .map((agreement, index) => ({ index, agreement }))
    .filter((one) => one.agreement.agrees);
}

function agreements(
  written: Amount | AmountData | string, sources: (Amount | AmountData | string)[], options: AgreeOptions, name: string,
): Agreement[] {
  const { strict, maxError } = known(options, ["strict", "maxError"], name);
  const [figure, amounts] = [amountOf(written), sources.map(amountOf)];
  const more = { strict, maxError: limit(maxError) };
  if (amounts.length < 2) return ask("agrees", "", given({ written: figure, sources: amounts }, more));
  handOver(amounts);
  return ask("agrees", "", given({ written: figure }, more));
}

/** The sum, refusing amounts that do not mean the same thing. */
export function total(amounts: Iterable<Amount | AmountData>, options: StrictOption = {}): Amount {
  return amountRead(ask("total", "", given({ amounts: list(amounts, "amounts") }, known(options, ["strict"], "total"))));
}

export type Style = "indian" | "international";
export type Unit =
  | "one" | "K" | "thousand" | "L" | "lakh" | "M" | "mn" | "million" | "Cr" | "crore" | "B" | "bn"
  | "billion" | "T" | "trillion";

export interface FormatOptions {
  /** Without it, only rupees are written the Indian way. */
  style?: Style;
  /** How many decimals to show. If that changes the value, the result starts with `~`. */
  digits?: number;
  /** The scale to write it in, whatever its size: for a column. */
  unit?: Unit;
  /** Another mark for the currency, such as `"$"` for US dollars, or false for none. */
  symbol?: string | false;
  /** False to leave the unit out, for a column whose header states it. */
  unitName?: boolean;
  /** False to leave `~` out. */
  roundedMark?: boolean;
  /** Write an amount below a tenth of `unit` in a smaller one. */
  stepDown?: boolean;
}

/** `€52 million`, or in the form that the options say. An amount is never written as zero. */
export function formatAmount(amount: Amount | AmountData, options: FormatOptions = {}): string {
  const said = known(
    options, ["style", "digits", "unit", "symbol", "unitName", "roundedMark", "stepDown"], "formatAmount",
  );
  const { digits, symbol } = said;
  if (digits !== undefined && !(Number.isInteger(digits) && digits >= 0 && digits <= 1000)) {
    throw new TypeError(`digits must be a whole number from 0, not ${digits}`);
  }
  if (symbol === "") throw new TypeError("symbol must be a mark, or false for none");
  return ask("format", "", given({ amount }, said));
}

/** `(US$ M)`: the header of a column whose cells leave out the currency and the unit. */
export function formatHeader(unit: Unit = "one", currency?: string | null, options: { symbol?: string } = {}): string {
  return ask("header", text(unit, "formatHeader"), { currency, ...known(options, ["symbol"], "formatHeader") });
}

export interface UnitOptions {
  style?: Style;
  /** "middle" fits the unit to the middle value, for a column with one row that is far larger. */
  by?: "largest" | "middle";
  /** "full" for "million" instead of "M". */
  names?: "short" | "full";
}

/** One unit for a whole column, to pass to `formatAmount`. Null, undefined and NaN are skipped. */
export function chooseUnit(
  values: Iterable<Amount | Numeric | null | undefined>, options: UnitOptions = {},
): Unit {
  const said = known(options, ["style", "by", "names"], "chooseUnit");
  const sizes: (Amount | string)[] = [];
  for (const value of list(values, "values")) {
    if (value === null || value === undefined || Number.isNaN(value)) continue;
    // The size of a number matters here, and not its last digit.
    if (value instanceof Amount) sizes.push(value);
    else sizes.push(typeof value === "number" ? String(value) : numeral(value, "value"));
  }
  return ask("unit", "", { ...said, values: sizes });
}

/** A cell to look at: see `ColumnReading`. */
export interface Issue {
  /** Its place in the column, from 0. */
  readonly row: number;
  /** "unclear" and "refused" were not read, "range" is not one value, "assumed" was read. */
  readonly status: "unclear" | "refused" | "range" | "assumed";
  readonly reason: string;
}

/** What `readColumn` found. */
export interface ColumnReading {
  /** One for each cell, null where nothing was read. */
  readonly amounts: readonly (Amount | null)[];
  readonly issues: readonly Issue[];
  /** What holds for the whole column. */
  readonly notes: readonly Note[];
  /** How many cells were empty, or a dash, or "nil". Those are not zero. */
  readonly blank: number;
  /** How many cells hold something that was not read. */
  readonly unread: number;
  readonly scale: Required<Scale> | null;
  /**
   * One number for each cell, as text, and null where there is no single value. It throws
   * `MismatchError` if the cells do not all mean the same kind of thing.
   */
  values(): (string | null)[];
  /** The currency of `values()`, or null if no cell and no header states exactly one. */
  currency(): string | null;
}

export interface ColumnOptions extends Omit<ReadOptions, "label"> {
  /** The column's own name. It is the header if `scale` is not given. */
  name?: string | null;
  /** The names of the rows, as many as there are cells, or one for all. */
  labels?: string | readonly (string | null | undefined)[];
  /** Whether `values()` throws if only some cells state a currency. By default a note says so. */
  strict?: boolean;
}

/**
 * Read every cell of a table's column. Numbers count as JavaScript prints them, but for whole ones
 * over 2^53: those have lost digits, and are refused.
 */
export function readColumn(
  cells: Iterable<string | number | bigint | null | undefined>, options: ColumnOptions = {},
): ColumnReading {
  const { name, labels, strict, ...settings } = known(
    options, [...TEXT, "basis", "name", "labels", "strict"], "readColumn",
  );
  const inexact: Issue[] = [];
  const all = list(cells, "cells").map((cell, row) => {
    if (cell === null || cell === undefined || Number.isNaN(cell)) return null;
    if (typeof cell === "string") return cell;
    if (typeof cell === "number" && Number.isInteger(cell) && !Number.isSafeInteger(cell)) {
      const reason = `${cell} is not exact as a number: give it as text or a bigint`;
      inexact.push({ row, status: "refused", reason });
      return null;
    }
    return [String(cell)];
  });
  const rows = typeof labels === "string" ? all.map(() => labels) : [...(labels ?? [])];
  if (rows.some((label) => typeof label !== "string" && label !== null && label !== undefined)) {
    throw new TypeError("labels are text, or null for a row without a name");
  }
  if (rows.length && rows.length !== all.length) {
    throw new TypeError(`${rows.length} labels for ${all.length} cells`);
  }
  type RawColumn = Omit<ColumnReading, "amounts" | "values" | "currency"> & {
    amounts: (ReadAmount | null)[];
    currencies: string[] | { code: string; message: string };
  };
  const asked = { cells: all, labels: rows, name, strict, settings: some(settings) ?? null };
  const { currencies, amounts: raw, ...rest } = ask<RawColumn>("column", "", asked);
  const amounts = raw.map((amount) => amount && amountRead(amount));
  const shared = (): string[] => {
    if (Array.isArray(currencies)) return currencies;
    throw errorFrom(currencies);
  };
  return {
    ...rest,
    issues: [...rest.issues, ...inexact].sort((a, b) => a.row - b.row),
    blank: rest.blank - inexact.length,
    unread: rest.unread + inexact.length,
    amounts,
    values() {
      shared();
      return amounts.map((amount) => (amount && !amount.isRange ? amount.low : null));
    },
    currency() {
      const [only, other] = shared();
      return only !== undefined && other === undefined ? only : null;
    },
  };
}

/** A tool for AI agents: its definition, and the schema of its answers. */
export interface Tool {
  definition: { name: ToolName; description: string; input_schema: Record<string, unknown> };
  output: Record<string, unknown>;
}

export type ToolName = "parse_amount" | "find_amounts" | "check_text";

/** The tool `parse_amount`. */
export function toolDefinition(): Tool {
  return toolDefinitions()[0] as Tool;
}

/**
 * All the tools: `parse_amount` reads one amount, `find_amounts` those in a text, and `check_text`
 * says which figures of a text its sources have.
 */
export function toolDefinitions(): Tool[] {
  return ask("tools");
}

/** Run a tool. A `TypeError` says how to fix a call that was malformed. */
export function callTool(args: Record<string, unknown>, name: ToolName = "parse_amount"): Record<string, unknown> {
  return ask("tool", text(name, "callTool"), args);
}

/** The version of the package. */
export function version(): string {
  return coreVersion();
}
