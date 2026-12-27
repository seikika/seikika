/**
 * What an action's form shows and sends, worked out from the action's `inputs` schema
 * (docs/design/minimal-ui.md §4). The server validates every request against the same schema.
 */
import type { ActionCondition, ActionInput, ActionInputs } from "../types";

export type Values = Record<string, unknown>;
/** What the reader typed or chose. A list of choices holds each chosen value as text. */
export type Entered = string | boolean | string[];
export type EnteredValues = Record<string, Entered>;
/** How a field is filled in. */
export type Control = "select" | "yes-no" | "checkbox" | "choices" | "lines" | "json" | "group" | "textarea" | "number" | "text";
export interface Option { value: string | number | boolean; label: string }
export interface Field {
  name: string;
  /** Where the entered value is kept. A conditional field keeps one value for each schema it can have. */
  key: string;
  /** Part of the ids that connect the field with its hint and its problem. */
  id: string;
  title: string;
  input: ActionInput;
  required: boolean;
  control: Control;
  options?: Option[];
  /** The fields of a nested object. */
  fields: Field[];
}
export interface Section { title?: string; description?: string; fields: Field[] }

const same = (a: unknown, b: unknown) => a === b || JSON.stringify(a) === JSON.stringify(b);

/** Whether a condition holds for the values given so far, as JSON Schema decides it: a missing input passes a comparison. */
export function holds(condition: ActionCondition, values: Values): boolean {
  const compare = (test: { const?: unknown; enum?: unknown[]; not?: { const?: unknown; enum?: unknown[] } }, value: unknown): boolean =>
    (!("const" in test) || same(test.const, value)) && (!test.enum || test.enum.some(item => same(item, value)))
    && (!test.not || !compare(test.not, value));
  return Object.entries(condition.properties ?? {}).every(([name, test]) => values[name] === undefined || compare(test, values[name]))
    && (condition.required ?? []).every(name => values[name] !== undefined)
    && (condition.allOf ?? []).every(part => holds(part, values))
    && (!condition.anyOf || condition.anyOf.some(part => holds(part, values)))
    && (!condition.not || !holds(condition.not, values));
}

/** The inputs a condition reads. */
function reads(condition: ActionCondition): string[] {
  return [...Object.keys(condition.properties ?? {}), ...condition.required ?? [],
    ...[...condition.allOf ?? [], ...condition.anyOf ?? [], ...condition.not ? [condition.not] : []].flatMap(reads)];
}

function controlOf(input: ActionInput, required: boolean, options?: Option[]): Control {
  if (options) return "select";
  if (input.type === "boolean") return input.default == null && !required ? "yes-no" : "checkbox";
  if (input.type === "array") return input.items?.enum ? "choices" : input.items?.type === "string" ? "lines" : "json";
  if (input.type === "object") return input.properties ? "group" : "json";
  if (input.type === "integer" || input.type === "number") return "number";
  return input["x-seikika-widget"] === "textarea" ? "textarea" : "text";
}

const labelled = (values: Option["value"][], names?: string[]): Option[] =>
  values.map((value, at) => ({ value, label: names?.[at] ?? String(value) }));
/** The choices of a list, each with its label. */
export const choicesOf = (input: ActionInput) => labelled(input.items?.enum ?? [], input.items?.enumNames);

function field(name: string, input: ActionInput, required: boolean, key: string, parent = "", computed?: string[]): Field {
  const id = parent + name.replace(/[^\w-]/g, char => "_" + char.codePointAt(0)!.toString(16) + "_");
  const options = computed ? labelled(computed) : input.enum && labelled(input.enum, input.enumNames);
  // A default for the whole object fills its fields.
  const whole = input.default && typeof input.default === "object" ? input.default as Values : {};
  return { name, key, id, title: input.title ?? name, input, required, options, control: controlOf(input, required, options),
    fields: Object.entries(input.type === "object" ? input.properties ?? {} : {})
      .sort(([a], [b]) => inOrder(input.required)(a, b))
      .map(([child, spec]) => field(child, child in whole ? { ...spec, default: whole[child] } : spec,
        input.required?.includes(child) ?? false, key + "\n" + child, id + ".")) };
}

// JSON keeps no order for the properties, so the required ones follow the order their author listed them in.
const rank = (required: string[] | undefined, name: string) => {
  const at = required?.indexOf(name) ?? -1;
  return at < 0 ? required?.length ?? 0 : at;
};
const inOrder = (required?: string[]) => (a: string, b: string) => rank(required, a) - rank(required, b);

/** The fields that apply for these values. A conditional field follows the input that decides about it. */
function applying(inputs: ActionInputs | null | undefined, values: Values, computed: Record<string, string[] | undefined>): Field[] {
  const always = inputs?.properties ?? {};
  const branches = (inputs?.allOf ?? []).flatMap(rule => {
    const branch = holds(rule.if, values) ? rule.then : rule.else;
    return branch ? [{ ...branch, reads: reads(rule.if) }] : [];
  });
  const required = [...inputs?.required ?? [], ...branches.flatMap(branch => branch.required ?? [])];
  const specs: Record<string, ActionInput> = Object.assign(Object.create(null), always);
  // A condition is more specific than the top level, so what it says about a field wins.
  for (const branch of branches) for (const [name, spec] of Object.entries(branch.properties ?? {})) specs[name] = { ...specs[name], ...spec };
  const names = Object.keys(always).sort(inOrder(inputs?.required));
  // A field may be decided by another conditional field, so each branch waits until its deciding field is placed.
  const under = new Map<string, string>();
  const follows = (name: string | undefined, decider: string) => {
    for (let at = name && under.get(name); at; at = under.get(at)) if (at === decider) return true;
    return false;
  };
  for (const waiting = [...branches]; waiting.length;) {
    const next = waiting.findIndex(branch => branch.reads.some(name => names.includes(name)));
    const [branch] = waiting.splice(Math.max(next, 0), 1);
    let at = Math.max(...branch.reads.map(name => names.indexOf(name)));
    const decider = names[at];
    while (at >= 0 && follows(names[at + 1], decider)) at++;
    const added = Object.keys(branch.properties ?? {}).filter(name => !names.includes(name)).sort(inOrder(branch.required));
    names.splice(at < 0 ? names.length : at + 1, 0, ...added);
    if (decider) for (const name of added) under.set(name, decider);
  }
  return names.map(name => field(name, specs[name], required.includes(name),
    name in always ? name : name + "\n" + JSON.stringify(specs[name]), "", computed[name]));
}

/** What a field shows before the reader touches it. */
export function initial({ input, control }: Field): Entered {
  const value = input.default;
  if (control === "checkbox") return value === true;
  if (control === "choices") return Array.isArray(value) ? value.map(String) : [];
  if (value == null) return "";
  if (control === "lines" && Array.isArray(value)) return value.join("\n");
  return typeof value === "object" ? JSON.stringify(value) : String(value);
}

/** What a field shows now. */
export const shown = (item: Field, entered: EnteredValues): Entered => entered[item.key] ?? initial(item);

const lines = (text: string) => text.split("\n").map(line => line.trim()).filter(Boolean);
const empty = (value: Entered) => value === "" || Array.isArray(value) && !value.length;

/** The reader's own values make an optional group count. Untouched, it counts when its defaults are complete. */
function groupCounts(group: Field, entered: EnteredValues) {
  if (group.required || group.fields.some(item => !same(shown(item, entered), initial(item)))) return true;
  const filled = (item: Field) => !empty(shown(item, entered));
  return group.fields.some(item => filled(item) && shown(item, entered) !== false)
    && group.fields.every(item => !item.required || filled(item));
}

/** The value to send for a field, or `undefined` when it has none. Throws, in words, when it cannot be read. */
export function read(item: Field, entered: EnteredValues): unknown {
  const raw = shown(item, entered);
  const { type } = item.input;
  if (item.control === "group") {
    if (!groupCounts(item, entered)) return;
    return collect(item.fields, entered);
  }
  if (item.control === "choices") {
    // Leaving out a list with a default would bring the default back.
    if (empty(raw) && !item.required && !(initial(item) as string[]).length) return;
    return choicesOf(item.input).filter(option => (raw as string[]).includes(String(option.value))).map(option => option.value);
  }
  if (typeof raw === "string" && item.control === "lines") {
    const list = lines(raw);
    return list.length ? list : undefined;
  }
  if (raw === "") return;
  if (type === "boolean") return raw === true || raw === "true";
  if (type === "integer" || type === "number") {
    const value = Number(raw);
    if (!Number.isFinite(value) || type === "integer" && !Number.isInteger(value)) throw new Error(type === "integer" ? "Enter a whole number." : "Enter a valid number.");
    return value;
  }
  if (item.control === "json") {
    let parsed: unknown;
    try { parsed = JSON.parse(String(raw)); } catch { throw new Error("Enter valid JSON for " + item.title + "."); }
    if (type === "array" ? !Array.isArray(parsed) : !parsed || Array.isArray(parsed) || typeof parsed !== "object") {
      throw new Error("Enter a JSON " + type + ".");
    }
    return parsed;
  }
  return raw;
}

/** The values to send: those of the fields that apply and have one. */
export function collect(fields: Field[], entered: EnteredValues): Values {
  const values: Values = Object.create(null);
  for (const item of fields) {
    const value = read(item, entered);
    if (value !== undefined) values[item.name] = value;
  }
  return values;
}

/**
 * The fields to show for what the reader entered. A default can make another condition hold, and
 * the server fills in the default of a field that is left empty, so this repeats until nothing changes.
 */
export function fieldsFor(inputs: ActionInputs | null | undefined, entered: EnteredValues, computed: Record<string, string[] | undefined> = {}): Field[] {
  let fields = applying(inputs, {}, computed);
  for (let round = 0; round < (inputs?.allOf?.length ?? 0) + 2 && inputs?.allOf?.length; round++) {
    const values: Values = Object.create(null);
    for (const item of fields) {
      let value: unknown;
      try { value = read(item, entered); } catch { value = shown(item, entered); }
      value ??= item.input.default;
      if (value != null) values[item.name] = value;
    }
    const next = applying(inputs, values, computed);
    if (same(next, fields)) break;
    fields = next;
  }
  return fields;
}

/** The form's groups in their order, without those that have nothing to show. Fields that no section names come last. */
export function sectionsFor(inputs: ActionInputs | null | undefined, fields: Field[]): Section[] {
  const left = new Map(fields.map(item => [item.name, item]));
  const sections: Section[] = (inputs?.["x-seikika-sections"] ?? []).map(({ title, description, inputs: names }) => ({ title, description,
    fields: names.flatMap(name => {
      const item = left.get(name);
      left.delete(name);
      return item ? [item] : [];
    }) }));
  return [...sections, { fields: [...left.values()] }].filter(section => section.fields.length);
}

/** Whether text meets an input's pattern. One this browser cannot read is left to the server. */
function fits(pattern: string | undefined, text: string) {
  if (!pattern) return true;
  try { return new RegExp(pattern, "u").test(text); } catch { return true; }
}

/** What to change: a value close to the reader's own that is accepted, when there is one. */
function correction(pattern: string | undefined, raw: string) {
  const close = raw.trim().toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");
  return close && close !== raw && fits(pattern, close) ? "Try “" + close + "”." : "Check it for spaces, capitals and special characters.";
}

/** A title inside a sentence. "AWS account" keeps its capitals. */
const inSentence = (title: string) => title.replace(/\b[A-Z][a-z]*\b/g, word => word.toLowerCase());

function textProblem(called: string, { minLength, maxLength, pattern }: ActionInput, raw: string) {
  const { length } = [...raw];
  if (maxLength != null && length > maxLength) return called + " can have at most " + maxLength + " characters. This has " + length + ".";
  if (minLength != null && length < minLength) return called + " needs at least " + minLength + " characters. This has " + length + ".";
  if (!fits(pattern, raw)) return "“" + raw + "” does not work as the " + inSentence(called) + ". " + correction(pattern, raw);
}

function listProblem(item: Field, list: unknown[]) {
  const { minItems, maxItems, uniqueItems, items } = item.input;
  const verb = item.control === "choices" ? "Choose" : "Enter";
  if (minItems != null && list.length < minItems) return verb + " at least " + minItems + " for " + item.title + ".";
  if (maxItems != null && list.length > maxItems) return verb + " at most " + maxItems + " for " + item.title + ".";
  if (item.control !== "lines") return;
  const twice = uniqueItems && list.find((entry, at) => list.indexOf(entry) !== at);
  if (twice) return "“" + String(twice) + "” is there twice.";
  for (const entry of list) {
    const problem = textProblem(item.title, items ?? {}, String(entry));
    if (problem) return problem;
  }
}

function problem(item: Field, entered: EnteredValues): string | undefined {
  let value: unknown;
  try { value = read(item, entered); } catch (reason) { return (reason as Error).message; }
  const { input, title } = item;
  if (value === undefined) {
    return item.required ? (item.options ? "Choose a value for " : "Enter a value for ") + title + "." : undefined;
  }
  if (item.options) return item.options.some(option => option.value === value) ? undefined : "Choose an allowed value for " + title + ".";
  if (Array.isArray(value)) return listProblem(item, value);
  if (typeof value === "string") return textProblem(title, input, value);
  if (typeof value === "number") {
    if (input.minimum != null && value < input.minimum) return title + " must be at least " + input.minimum + ".";
    if (input.maximum != null && value > input.maximum) return title + " must be at most " + input.maximum + ".";
  }
}

/** Each value the action would refuse, in words, by the field's key, before anything is sent. */
export function problems(fields: Field[], entered: EnteredValues): Record<string, string> {
  const found: Record<string, string> = {};
  for (const item of fields) {
    if (item.control === "group") {
      if (groupCounts(item, entered)) Object.assign(found, problems(item.fields, entered));
      continue;
    }
    const said = problem(item, entered);
    if (said) found[item.key] = said;
  }
  return found;
}

/** What the form calls each input of a request, whatever condition it was under. */
export function titles(inputs: ActionInputs | null | undefined, values: Values): Record<string, string> {
  return Object.fromEntries(applying(inputs, values, {}).map(item => [item.name, item.title]));
}
