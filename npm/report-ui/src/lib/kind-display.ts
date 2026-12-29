import { principalLabel, words } from "@seikika/ui/entity";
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
  /** Which way the value improves, when the kind's display says so. */
  better?: "lower" | "higher";
}

/** A kind's display, resolved against its fields: the summary field, featured facts and grid grouping. */
export interface KindDisplay {
  summary: string;
  facts: ShownField[];
  /** Every field a reader can add as a column, featured ones first. Objects are left out. */
  fields: ShownField[];
  groupBy?: string;
  /** The field cards and the grid first sort by, and whether largest first. */
  sortBy?: { field: string; desc: boolean };
}

/** `testsPerKloc` → "Tests per kloc"; `ci.coverage` → "Ci coverage"; `HTTPServer` → "Http server".
 * The same rule as the kit's `words` and the Rust page text. */
export function fieldLabel(name: string): string {
  const spaced = words(name);
  return spaced.charAt(0).toUpperCase() + spaced.slice(1);
}

/**
 * A field's words on a kind's pages. An extension field such as `ocr.code` reads as its owner
 * labelled it: the fact's label, or the field's words, after the namespace's label
 * ("Reviewed by Open Code Review: Code"), so two extensions' `code` stay apart.
 */
export function kindFieldLabel(D: Pick<CatalogReport, "kinds">, kind: string, name: string): string {
  // The reserved Action is a definition. Only run evidence can establish
  // that a particular request succeeded.
  if (kind === "Action" && D.kinds?.Action?.reserved && name === "verified") return "Verification configured";
  const dot = name.indexOf(".");
  if (dot < 0) return fieldLabel(name);
  const namespace = D.kinds?.[kind]?.namespaces?.[name.slice(0, dot)];
  if (!namespace) return fieldLabel(name);
  const leaf = name.slice(dot + 1);
  const fact = namespace.facts?.find(f => typeof f !== "string" && f.field === leaf);
  const words = (fact && typeof fact !== "string" && fact.label) || fieldLabel(leaf);
  return namespace.label ? namespace.label + ": " + words : words;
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
    field: name, label: label || kindFieldLabel(D, kind, name), unit, type: typeOf(name),
    description: declared[name]?.description ?? undefined, featured,
  });
  const facts = (def?.display?.facts ?? []).flatMap(fact => {
    const name = typeof fact === "string" ? fact : fact.field;
    if (!names.has(name)) return [];
    return [typeof fact === "string" ? shown(name, true) : { ...shown(name, true, fact.label ?? undefined, fact.unit ?? undefined), ...(fact.better ? { better: fact.better } : {}) }];
  });
  // Without display facts the core names the fields the kind's scorecards read; failing that (or in
  // a report from before it did), a kind with no display features its first four numeric or yes/no fields.
  const inferred = facts.length ? [] : (def?.inferredFacts ?? []).filter(name => names.has(name)).map(name => shown(name, true));
  const auto = facts.length || inferred.length || def?.display ? [] : [...names]
    .filter(name => ["integer", "number", "boolean"].includes(typeOf(name)) && !HIDDEN.has(name)).slice(0, 4).map(name => shown(name, true));
  const featured = facts.length ? facts : inferred.length ? inferred : auto;
  const picked = new Set(featured.map(fact => fact.field));
  const summary = def?.display?.summary ?? "description";
  const rest = [...names].filter(name => !picked.has(name) && name !== summary && typeOf(name) !== "object")
    .sort((a, b) => a.localeCompare(b)).map(name => shown(name, false));
  const groupBy = def?.display?.groupBy;
  const sort = def?.display?.sortBy;
  const sortField = sort?.replace(/^-/, "");
  return {
    summary, facts: featured, fields: [...featured, ...rest], groupBy: groupBy && names.has(groupBy) ? groupBy : undefined,
    sortBy: sort && sortField && names.has(sortField) ? { field: sortField, desc: sort.startsWith("-") } : undefined,
  };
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

/** Whether a value stands for another entity: a reference, or the id of a group or user in a text field. */
export function names(field: ShownField, value: unknown): value is string {
  return typeof value === "string" && (field.type === "ref" || principalLabel(value) !== value);
}

/** A fact as words: `11,608`, `92%`, `yes`, `3` for a list of three, the name `name` gives a
 * reference, or the text. A value the
 * reader may not see says so, with who can, rather than reading as missing. */
export function factText(field: ShownField, raw: unknown, name?: (id: string) => string | undefined): string {
  const lock = raw as { redacted?: boolean; visible_to?: string; reason?: string } | null;
  if (lock && typeof lock === "object" && lock.redacted) return "🔒 " + (lock.visible_to ? "Visible to " + lock.visible_to : lock.reason ?? "Permission required");
  const value = factValue(field, raw);
  if (value === undefined || value === "") return "—";
  if (typeof value === "boolean") return value ? "yes" : "no";
  if (typeof value === "string" && names(field, value)) return name?.(value) || principalLabel(value);
  // A rubric's criterion is a name that a person gave it, written as an id. Every field still has the id.
  if (field.featured && field.field === "criterion") return fieldLabel(String(value));
  if (typeof value === "number") {
    const n = value.toLocaleString("en");
    return field.unit ? (field.unit === "%" ? n + "%" : n + " " + field.unit) : n;
  }
  return value;
}
