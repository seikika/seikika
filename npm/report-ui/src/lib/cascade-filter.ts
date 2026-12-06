/** How a property filter compares an entity's value with the filter's operand. */
export type FilterOp = "eq" | "ne" | "contains" | "gt" | "lt" | "before" | "after";

/** The kind of value a property holds across the entities in view. */
export type FieldType = "text" | "number" | "date" | "boolean";

/** One property filter shown as a chip on the catalog grid. */
export interface PropertyFilter {
  field: string;
  /** Stable group key for `eq` and `ne`. */
  key?: string;
  /** Display value for `eq` and `ne`; the typed operand for the other operators. */
  value: string;
  /** Saved filters from before operators existed have none, and mean `eq`. */
  op?: FilterOp;
}

/** Operator words a reader sees, in the order the cascade lists them. */
export const OPERATORS: Record<FilterOp, { label: string; symbol: string; needsInput: boolean }> = {
  eq: { label: "is", symbol: "is", needsInput: false },
  ne: { label: "is not", symbol: "is not", needsInput: false },
  contains: { label: "contains…", symbol: "contains", needsInput: true },
  gt: { label: "greater than…", symbol: ">", needsInput: true },
  lt: { label: "less than…", symbol: "<", needsInput: true },
  before: { label: "before…", symbol: "before", needsInput: true },
  after: { label: "after…", symbol: "after", needsInput: true },
};

/** Which operators a field type offers. */
export function operatorsFor(type: FieldType): FilterOp[] {
  if (type === "number") return ["eq", "ne", "gt", "lt"];
  if (type === "date") return ["eq", "ne", "before", "after"];
  if (type === "boolean") return ["eq", "ne"];
  return ["eq", "ne", "contains"];
}

const ISO_DATE = /^\d{4}-\d{2}-\d{2}(?:[T ][\d:.]+(?:Z|[+-]\d\d:?\d\d)?)?$/i;

/** Classify raw values: numbers, ISO dates and booleans when every present value is one; otherwise text. */
export function inferFieldType(values: readonly unknown[]): FieldType {
  const present = values.filter(value => value !== null && value !== undefined && value !== "");
  if (!present.length) return "text";
  if (present.every(value => typeof value === "boolean")) return "boolean";
  if (present.every(value => typeof value === "number" && Number.isFinite(value))) return "number";
  if (present.every(value => typeof value === "string" && ISO_DATE.test(value) && Number.isFinite(Date.parse(value)))) return "date";
  return "text";
}

/** Parse a typed operand for a field type, or explain why it cannot be used. */
export function parseOperand(type: FieldType, op: FilterOp, input: string | number | null | undefined): { ok: true; value: string } | { ok: false; error: string } {
  const value = String(input ?? "").trim();
  if (!value) return { ok: false, error: "Enter a value." };
  if ((op === "gt" || op === "lt") && !Number.isFinite(Number(value))) return { ok: false, error: "Enter a number, such as 10 or 2.5." };
  if ((op === "before" || op === "after") && !(ISO_DATE.test(value) && Number.isFinite(Date.parse(value))))
    return { ok: false, error: "Enter a date as YYYY-MM-DD." };
  if (type === "number" && op === "contains") return { ok: false, error: "Numbers compare with greater than or less than." };
  return { ok: true, value };
}

/**
 * Whether one entity passes one filter.
 * `key` and `label` are the entity's group key and display value for the filter's field;
 * `raw` is its underlying field value, used by the comparison operators and `contains`.
 * `null` means the entity has no value, so only `ne` can pass; `undefined` means the dimension has no
 * raw value (kind, source, a relationship), so `contains` reads the label.
 */
export function passesFilter(filter: PropertyFilter, key: string, label: string, raw: unknown): boolean {
  const op = filter.op ?? "eq";
  switch (op) {
    case "eq": return key === filter.key;
    case "ne": return key !== filter.key;
    case "contains": {
      if (raw === null) return false;
      const text = typeof raw === "string" || typeof raw === "number" ? String(raw) : label;
      return text.toLowerCase().includes(filter.value.toLowerCase());
    }
    case "gt":
    case "lt": {
      const n = typeof raw === "number" ? raw : Number(raw);
      if (raw === null || raw === undefined || raw === "" || !Number.isFinite(n)) return false;
      return op === "gt" ? n > Number(filter.value) : n < Number(filter.value);
    }
    case "before":
    case "after": {
      if (typeof raw !== "string") return false;
      const at = instant(raw), operand = instant(filter.value);
      if (!Number.isFinite(at) || !Number.isFinite(operand)) return false;
      return op === "before" ? at < operand : at > operand;
    }
  }
}

/** Milliseconds for an ISO date or datetime. A value without an offset is read as UTC, so every reader's timezone compares it the same way. */
function instant(value: string): number {
  if (value.length === 10) return Date.parse(value + "T00:00:00Z");
  return Date.parse(/(?:Z|[+-]\d\d:?\d\d)$/i.test(value) ? value : value + "Z");
}

/** The chip text for one filter, such as `tier is critical` or `size > 10`. */
export function describeFilter(filter: PropertyFilter, title: string): string {
  return `${title} ${(OPERATORS[filter.op ?? "eq"] ?? OPERATORS.eq).symbol} ${filter.value}`;
}

/**
 * Append one property filter, show that path, then clear the path on a later turn.
 * The clear touches only the selection, so a second filter committed before the
 * turn runs is kept.
 *
 * A path is `[field, value]` (an older equality path), `[field, op, value]` for `eq` and `ne`,
 * or `[field, op]` for an operator that needs a typed operand. That last case calls `askOperand`
 * and adds nothing until the reader enters one.
 */
export function commitCascadeFilter(
  filters: readonly PropertyFilter[],
  paths: readonly (readonly string[])[],
  resolve: (field: string, key: string) => { label: string } | undefined,
  setFilters: (filters: PropertyFilter[]) => void,
  setSelection: (selection: string[][]) => void,
  afterTick: (run: () => void) => void,
  askOperand?: (field: string, op: FilterOp) => void,
): void {
  const path = paths[0];
  if (!path || path.length < 2) return;
  const field = path[0];
  if (field === undefined) return;
  const op = (Object.hasOwn(OPERATORS, path[1] ?? "") ? path[1] : undefined) as FilterOp | undefined;
  if (op && OPERATORS[op].needsInput) {
    if (path.length !== 2 || !askOperand) return;
    askOperand(field, op);
    setSelection([path.slice()]);
    afterTick(() => setSelection([]));
    return;
  }
  const key = op ? path[2] : path[1];
  if (key === undefined) return;
  const choice = resolve(field, key);
  if (!choice || filters.some(filter => filter.field === field)) return;
  setFilters([...filters, op && op !== "eq" ? { field, key, value: choice.label, op } : { field, key, value: choice.label }]);
  setSelection([path.slice()]);
  afterTick(() => setSelection([]));
}
