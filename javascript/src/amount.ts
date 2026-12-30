import { ask, json, options as known, text } from "./core.ts";
import { RangeNotSupported } from "./errors.ts";

export type Kind = "amount" | "percent";
export type Basis = "gross" | "net" | "unspecified";

/** Something that was assumed or left open. */
export interface Note {
  /** For programs: it stays as it is, while the words may change. */
  readonly code: string;
  readonly text: string;
}

/** An amount as plain data, as `JSON.stringify` writes it. */
export interface AmountData {
  /** Exact decimals, as text: a JavaScript number cannot hold most of them. */
  readonly low: string;
  readonly high: string;
  readonly kind?: Kind;
  /** ISO code, or null when it was not written or is shared by several countries. */
  readonly currency?: string | null;
  /** What a shared mark could be: `$` gives USD, SGD, AUD and others. */
  readonly currencyOptions?: readonly string[];
  readonly basis?: Basis;
  readonly approximate?: boolean;
  /** Size of the last digit written: 100000 for "5.0 million", 1000000 for "5 million". */
  readonly quantum?: string | null;
  /** 1 when everything was written, 0.8 when something was assumed, 0.5 when part is open. */
  readonly confidence?: number;
  readonly notes?: readonly Note[];
  readonly text?: string;
}

/** Whether what only one of two amounts states, such as the currency, is an error. */
export interface StrictOption {
  /** By default it is taken to hold for the other, with a note. For `compare` it is an error. */
  strict?: boolean;
}

/** What `Amount.of` takes for a number. Text is exact; a `number` counts as JavaScript prints it. */
export type Numeric = string | number | bigint;

export function numeral(value: Numeric, name: string): string {
  if (typeof value === "string" || typeof value === "bigint") return String(value).trim();
  if (typeof value !== "number") throw new TypeError(`${name} must be text, a number or a bigint`);
  if (!Number.isFinite(value) || (Number.isInteger(value) && !Number.isSafeInteger(value))) {
    throw new TypeError(`${name} ${value} is not exact as a number: give it as text or a bigint`);
  }
  return String(value);
}

/** What an amount is to the core as JSON, from inside the class, where it is kept. */
let written: (amount: Amount) => string;

/**
 * One amount, one percentage, or a range of either. It does not change.
 *
 * `low` and `high` are equal unless a range was written.
 */
export class Amount implements Required<AmountData> {
  readonly low!: string;
  readonly high!: string;
  readonly kind!: Kind;
  readonly currency!: string | null;
  readonly currencyOptions!: readonly string[];
  readonly basis!: Basis;
  readonly approximate!: boolean;
  readonly quantum!: string | null;
  readonly confidence!: number;
  readonly notes!: readonly Note[];
  readonly text!: string;
  readonly #range!: boolean;
  /** Both are worked out when they are first asked for. */
  #string: string | undefined;
  #sent: string | undefined;

  /** An amount from plain data, such as `JSON.parse` gives. It is checked. */
  constructor(data: AmountData) {
    // What comes from the core needs no check. Nobody else can say so of their data.
    const read = data === (fresh as unknown) ? fresh : ask<ReadAmount>("amount", "", sent(data));
    this.low = read[0];
    this.high = read[1] ?? read[0];
    this.kind = read[2];
    this.currency = read[3];
    this.currencyOptions = fixed(read[4]);
    this.basis = read[5];
    this.approximate = read[6];
    this.quantum = read[7];
    this.confidence = read[8];
    this.notes = fixed(read[9]);
    this.text = read[10] ?? around;
    this.#range = read[11];
    Object.freeze(this);
  }

  /** An amount from a number you already have. */
  static of(
    value: Numeric, currency: string | null = null, options: { basis?: Basis; kind?: Kind } = {},
  ): Amount {
    const number = numeral(value, "value");
    return new this({ low: number, high: number, currency, ...known(options, ["basis", "kind"], "Amount.of") });
  }

  get isRange(): boolean {
    return this.#range;
  }

  /** The number, exactly. A range has two, so it throws: use `low` and `high`. */
  get value(): string {
    if (this.isRange) {
      throw new RangeNotSupported(`${this} is a range with no single value; use .low and .high`);
    }
    return this.low;
  }

  /** The closest `number`. Most decimals, and whole numbers over 2^53, are not exact in one. */
  toNumber(end: "low" | "high" | "value" = "value"): number {
    return Number(this[end]);
  }

  /** The value counted in a scale: `€1.2bn` to `"million"` is `"1200"`. */
  to(scale: string): string {
    return ask("to", text(scale, "to"), given({ amount: this }));
  }

  /** The sum. It throws if the two do not mean the same thing. */
  add(other: Amount, options: StrictOption = {}): Amount {
    return amountRead(ask("add", "", given({ a: this, b: other }, known(options, STRICT, "add"))));
  }

  /** The difference. It throws if the two do not mean the same thing. */
  subtract(other: Amount, options: StrictOption = {}): Amount {
    return amountRead(ask("subtract", "", given({ a: this, b: other }, known(options, STRICT, "subtract"))));
  }

  /**
   * -1, 0 or 1, for `sort`. It throws if the two do not mean the same thing, and also if only one
   * of them states a currency or a basis: the answer has no place for a note. With
   * `{ strict: false }` that is taken to hold for both.
   */
  compare(other: Amount, options: StrictOption = {}): -1 | 0 | 1 {
    return ask("compare", "", given({ a: this, b: other }, { strict: true, ...known(options, STRICT, "compare") }));
  }

  /**
   * Whether both mean the same, so that `5.2 Cr` equals `52 million`. How they were written and
   * how sure the readings are does not count.
   */
  equals(other: AmountData): boolean {
    return ask("equal", "", given({ a: this, b: other }));
  }

  /** Text that reads as the same amount: `€5.2 million`. */
  toString(): string {
    return (this.#string ??= ask<string>("text", "", sent(this)));
  }

  toJSON(): Required<AmountData> {
    const { ...data } = this as Required<AmountData>;
    return data;
  }

  static {
    // An amount does not change, so it is written once. The class is not to be named in here, or
    // the bundler gives it another name.
    written = (amount) => (amount.#sent ??= json({
      "#": [
        amount.low, amount.high, amount.kind, amount.currency, amount.currencyOptions, amount.basis,
        amount.approximate, amount.quantum, amount.confidence, amount.notes, amount.text,
      ],
    }));
  }
}

/** An amount, or data for one, as JSON for the core. */
export function sent(amount: AmountData): string {
  return amount instanceof Amount ? written(amount) : (JSON.stringify(amount) === undefined ? "null" : json(amount));
}

/** What goes with a question, as JSON: amounts, and then the rest. */
export function given(amounts: Record<string, AmountData | readonly AmountData[]>, rest: object = {}): string {
  const parts: string[] = [];
  for (const name in amounts) {
    const one = amounts[name] as AmountData | readonly AmountData[];
    parts.push(`"${name}":${Array.isArray(one) ? listed(one) : sent(one as AmountData)}`);
  }
  const more = json(rest);
  if (more !== "{}") parts.push(more.slice(1, -1));
  return `{${parts.join(",")}}`;
}

export function listed(amounts: readonly AmountData[]): string {
  return `[${amounts.map(sent).join(",")}]`;
}

/** An amount as the core gives it, in the order of `Amount` in crates/amount-wrangler-wasm/src/values.rs. */
export type ReadAmount = readonly [
  low: string,
  /** Null if it is written like `low`. */
  high: string | null,
  kind: Kind,
  currency: string | null,
  currencyOptions: readonly string[],
  basis: Basis,
  approximate: boolean,
  quantum: string | null,
  confidence: number,
  notes: readonly Note[],
  /** Null if it is that of the reading around it. */
  text: string | null,
  isRange: boolean,
];

const STRICT = ["strict"] as const;
const NONE: readonly never[] = Object.freeze([]);

/** A list that does not change, nor do the notes in it. */
function fixed<T>(list: readonly T[]): readonly T[] {
  if (!list.length) return NONE;
  for (const item of list) Object.freeze(item);
  return Object.freeze(list);
}

/** What the core gave last, which `new Amount` knows by it. */
let fresh = [] as unknown as ReadAmount;
/** The text of the reading around it. */
let around = "";

export function amountRead(data: ReadAmount, text = ""): Amount {
  fresh = data;
  around = text;
  return new Amount(data as unknown as AmountData);
}
