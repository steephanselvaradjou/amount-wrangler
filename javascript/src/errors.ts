/** What kind of error it is. The codes stay as they are, while the messages may change. */
export type ErrorCode =
  | "not_an_amount" | "ambiguous" | "currency_mismatch" | "basis_mismatch" | "kind_mismatch"
  | "range_not_supported" | "too_far_apart";

/** Every error that this library throws on purpose, but for a wrong setting: that is a `TypeError`. */
export class AmountError extends Error {
  readonly code: ErrorCode;

  constructor(code: ErrorCode, message: string) {
    super(message);
    this.name = new.target.name;
    this.code = code;
  }
}

/** The text is not one amount. */
export class NotAnAmount extends AmountError {
  constructor(message: string) {
    super("not_an_amount", message);
    this.name = "NotAnAmount";
  }
}

/** The text has more than one sensible reading. */
export class AmbiguousAmount extends AmountError {
  /** What it could mean, where that can be told. */
  readonly readings: readonly string[];

  constructor(message: string, readings: readonly string[] = []) {
    super("ambiguous", message);
    this.name = "AmbiguousAmount";
    this.readings = readings;
  }
}

/** Two amounts that do not mean the same thing, or an amount that contradicts its header. */
export class MismatchError extends AmountError {
  constructor(code: ErrorCode, message: string) {
    super(code, message);
    this.name = "MismatchError";
  }
}

/** A range has no single value, so it cannot be added or compared. */
export class RangeNotSupported extends AmountError {
  constructor(message: string) {
    super("range_not_supported", message);
    this.name = "RangeNotSupported";
  }
}

export function errorFrom(error: { code: string; message: string; readings?: string[] }): Error {
  const { code, message } = error;
  switch (code) {
    case "not_an_amount":
      return new NotAnAmount(message);
    case "ambiguous":
      return new AmbiguousAmount(message, error.readings);
    case "currency_mismatch":
    case "basis_mismatch":
    case "kind_mismatch":
      return new MismatchError(code, message);
    case "range_not_supported":
      return new RangeNotSupported(message);
    case "too_far_apart": {
      const far = new AmountError(code, message);
      far.name = "AmountError";
      return far;
    }
    default:
      return new TypeError(message);
  }
}
