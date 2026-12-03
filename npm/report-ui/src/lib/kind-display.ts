import type { CatalogReport } from "../types";

/** One field as readers see it: its words, its type and how a value of it is drawn. */
export interface ShownField {
  /** Field name on the entity. */
  field: string;
  /** Column header and card label. */
  label: string;
  /** Unit after a number, such as `%`. */
  unit?: string;
  /** The manifest type: string, integer, number, boolean, enum, ref, list or object. */
  type: string;
  /** What the field means, from the manifest. */
  description?: string;
  /** Whether the kind's display lists it among the facts that matter most. */
  featured: boolean;
}

/** A kind's display, resolved against its fields: the summary field, featured facts and grid grouping. */
export interface KindDisplay {
  summary: string;
  facts: ShownField[];
  /** Every field a reader can add as a column, featured ones first. Objects are left out. */
  fields: ShownField[];
  groupBy?: string;
}

/** `testsPerKloc` → "Tests per kloc"; `ci.coverage` → "Ci coverage". */
export function fieldLabel(name: string): string {
  const words = name.replace(/\./g, " ").replace(/([a-z0-9])([A-Z])/g, "$1 $2").replace(/([A-Z]+)([A-Z][a-z])/g, "$1 $2").toLowerCase();
  return words.charAt(0).toUpperCase() + words.slice(1);
}

function inferType(values: unknown[]): string {
  const seen = values.find(value => value !== undefined && value !== null);
  if (typeof seen === "number") return Number.isInteger(seen) ? "integer" : "number";
  if (typeof seen === "boolean") return "boolean";
  if (Array.isArray(seen)) return "list";
  if (seen && typeof seen === "object") return "object";
  return "string";
}

const HIDDEN = new Set(["hash", "subjectHash", "rubricHash"]);

/**
 * A field's value on an entity. An extension field such as `ci.coverage` is declared with its
 * namespace but stored nested (`{ci: {coverage}}`), the same rule the derive step reads it by.
 */
export function fieldValue(fields: Record<string, unknown> | undefined, name: string): unknown {
  if (!fields) return undefined;
  if (name in fields) return fields[name];
  const dot = name.indexOf(".");
  if (dot < 0) return undefined;
  const space = fields[name.slice(0, dot)];
  return space && typeof space === "object" && !Array.isArray(space) ? (space as Record<string, unknown>)[name.slice(dot + 1)] : undefined;
}

/**
 * How a kind's entities are shown. The manifest's `display` wins; without one, the first four
 * numeric or yes/no fields stand in, so a new kind still shows something beside its name.
 * Reports from before field types were published fall back to the values themselves.
 */
export function kindDisplay(D: CatalogReport, kind: string): KindDisplay {
  const def = D.kinds?.[kind];
  const ids = D.catalog?.[kind] ?? [];
  const declared = def?.fields ?? {};
  const names = new Set(Object.keys(declared));
  if (!names.size) for (const id of ids) for (const name of Object.keys(D.entities?.[id]?.fields ?? {})) names.add(name);
  const typeOf = (name: string) => declared[name]?.type
    ?? inferType(ids.map(id => fieldValue(D.entities?.[id]?.fields, name)));
  const shown = (name: string, featured: boolean, label?: string, unit?: string): ShownField => ({
    field: name, label: label || fieldLabel(name), unit, type: typeOf(name),
    description: declared[name]?.description ?? undefined, featured,
  });
  const facts = (def?.display?.facts ?? []).flatMap(fact => {
    const name = typeof fact === "string" ? fact : fact.field;
    if (!names.has(name)) return [];
    return [typeof fact === "string" ? shown(name, true) : shown(name, true, fact.label ?? undefined, fact.unit ?? undefined)];
  });
  const auto = facts.length || def?.display ? [] : [...names]
    .filter(name => ["integer", "number", "boolean"].includes(typeOf(name)) && !HIDDEN.has(name)).slice(0, 4).map(name => shown(name, true));
  const featured = facts.length ? facts : auto;
  const picked = new Set(featured.map(fact => fact.field));
  const summary = def?.display?.summary ?? "description";
  const rest = [...names].filter(name => !picked.has(name) && name !== summary && typeOf(name) !== "object")
    .sort((a, b) => a.localeCompare(b)).map(name => shown(name, false));
  const groupBy = def?.display?.groupBy;
  return { summary, facts: featured, fields: [...featured, ...rest], groupBy: groupBy && names.has(groupBy) ? groupBy : undefined };
}

/** Whether a field's values compare as numbers in the grid. A list counts its items. */
export function numericField(field: ShownField) {
  return field.type === "integer" || field.type === "number" || field.type === "list";
}

/** The value a grid sorts and filters on: a list's item count, a number, a yes/no, or the text. */
export function factValue(field: ShownField, raw: unknown): string | number | boolean | undefined {
  if (raw === undefined || raw === null) return undefined;
  if (field.type === "list") return Array.isArray(raw) ? raw.length : undefined;
  if (typeof raw === "number" || typeof raw === "boolean") return raw;
  if (typeof raw === "string") return raw;
  return undefined;
}

/** A fact as words: `11,608`, `92%`, `yes`, `3` for a list of three, or the text. A value the
 * reader may not see says so, with who can, rather than reading as missing. */
export function factText(field: ShownField, raw: unknown): string {
  const lock = raw as { redacted?: boolean; visible_to?: string; reason?: string } | null;
  if (lock && typeof lock === "object" && lock.redacted) return "🔒 " + (lock.visible_to ? "Visible to " + lock.visible_to : lock.reason ?? "Permission required");
  const value = factValue(field, raw);
  if (value === undefined || value === "") return "—";
  if (typeof value === "boolean") return value ? "yes" : "no";
  if (typeof value === "number") {
    const n = value.toLocaleString("en");
    return field.unit ? (field.unit === "%" ? n + "%" : n + " " + field.unit) : n;
  }
  return value;
}
