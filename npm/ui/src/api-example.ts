import type { Json } from "./api";

/** What an example is for: a request leaves out what only the server sets, a response what only a client sends. */
export type Direction = "request" | "response";

const UNKNOWN = Symbol("unknown");
/** Facts arrive as JSON text. One the server cut short is no fact. */
function parsed(text: unknown): unknown {
  if (typeof text !== "string") return UNKNOWN;
  try { return JSON.parse(text); } catch { return UNKNOWN; }
}

const FORMATS: Record<string, string> = {
  "date-time": "2027-01-15T09:30:00Z", date: "2027-01-15", time: "09:30:00Z", duration: "PT30M", email: "name@example.com",
  uuid: "123e4567-e89b-12d3-a456-426614174000", uri: "https://example.com", url: "https://example.com", "uri-reference": "/path",
  hostname: "example.com", ipv4: "192.0.2.1", ipv6: "2001:db8::1", byte: "ZXhhbXBsZQ==", password: "********",
};

const limit = (schema: Json, key: string) => {
  const value = parsed(schema[key]);
  return typeof value === "number" ? value : undefined;
};
const typesOf = (schema: Json): string[] => String(schema.type ?? "").split(" or ").filter(type => type && type !== "null");

function text(schema: Json) {
  let value = FORMATS[schema.format] ?? "string";
  if (FORMATS[schema.format]) return value;
  const least = limit(schema, "minLength") ?? 0;
  if (value.length < least) value = value.padEnd(Math.min(least, 200), "x");
  return value.slice(0, limit(schema, "maxLength"));
}

function number(schema: Json, whole: boolean) {
  const [least, most] = [limit(schema, "minimum"), limit(schema, "maximum")];
  const value = least ?? (most !== undefined && most < 1 ? most : 1);
  return whole ? Math.ceil(value) : value;
}

const isRecord = (value: unknown): value is object => typeof value === "object" && value !== null && !Array.isArray(value);
/** One object with every part's fields. `fromEntries` keeps a field called `__proto__` a field. */
const merged = (parts: object[]) => Object.fromEntries(parts.flatMap(part => Object.entries(part)));

/** A value the schema allows, or `UNKNOWN` where the definition does not say enough. */
function sample(schema: Json, direction: Direction): unknown {
  if (!schema || schema.recursive || schema.external) return UNKNOWN;
  for (const key of ["example", "const", "default"]) {
    const value = parsed(schema[key]);
    if (value !== UNKNOWN) return value;
  }
  const types = typesOf(schema);
  if (schema.enum?.length) {
    const [first] = schema.enum;
    const value = types.length && !types.includes("string") ? parsed(first) : first;
    return value === UNKNOWN ? first : value;
  }
  const choice = schema.oneOf ?? schema.anyOf;
  const parts = [...schema.allOf ?? [], ...choice?.length ? [choice.find((part: Json) => sample(part, direction) !== UNKNOWN)] : []]
    .map((part: Json) => sample(part, direction)).filter(value => value !== UNKNOWN);
  if (schema.properties || schema.values || types[0] === "object") {
    return merged([...parts.filter(isRecord), fields(schema, direction)]);
  }
  if (parts.length) {
    return parts.every(isRecord) ? merged(parts) : parts[0];
  }
  switch (types[0]) {
    case "array": {
      const item = sample(schema.items, direction);
      return item === UNKNOWN ? [] : [item];
    }
    case "string": return text(schema);
    case "integer": return number(schema, true);
    case "number": return number(schema, false);
    case "boolean": return true;
    default: return UNKNOWN;
  }
}

function fields(schema: Json, direction: Direction) {
  const hidden = direction === "request" ? "readOnly" : "writeOnly";
  const out: [string, unknown][] = [];
  for (const property of schema.properties ?? []) {
    if (property.schema?.[hidden] || property.schema?.deprecated && !property.required) continue;
    const value = sample(property.schema, direction);
    // A required field stays in view even when nothing says what goes in it.
    if (value !== UNKNOWN) out.push([property.name, value]);
    else if (property.required) out.push([property.name, null]);
  }
  if (!out.length && schema.values) {
    const value = sample(schema.values, direction);
    if (value !== UNKNOWN) out.push(["key", value]);
  }
  return Object.fromEntries(out);
}

const JSON_TYPE = /^(?:application|text)\/(?:[\w.+-]+\+)?json(?:\s*;|$)/i;

/**
 * An example of a JSON body made from its schema, for a definition whose author gave none. It is
 * undefined when the schema says too little, or is only shown in part, to make an honest one.
 */
export function exampleFrom(media: string, schema: Json, direction: Direction): string | undefined {
  if (!JSON_TYPE.test(media) || partial(schema)) return;
  const value = sample(schema, direction);
  if (value === UNKNOWN || value && typeof value === "object" && !Object.keys(value).length) return;
  return JSON.stringify(value, null, 2);
}

/** Whether the server left out part of a schema, so that a body made from it could lack required fields. */
function partial(schema: Json): boolean {
  if (!schema || typeof schema !== "object") return false;
  return Boolean(schema.truncated) || [schema.items, schema.values, ...(schema.properties ?? []).map((property: Json) => property.schema),
    ...schema.allOf ?? [], ...schema.oneOf ?? [], ...schema.anyOf ?? []].some(partial);
}
