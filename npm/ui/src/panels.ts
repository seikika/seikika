// The bodies of GET /v1/entities/{id}/panels and /panels/{panel} (docs/design/tool-panels.md).

export interface Listed {
  name: string;
  title: string;
  /** The tool is asked when someone looks. Otherwise the connector sent the records before. */
  live: boolean;
  /** It gathers the lines of everything the entity owns. */
  team: boolean;
}

export interface Item {
  key: string;
  title: string;
  url: string | null;
  status: string | null;
  tone: "success" | "accent" | "warning" | "danger" | "neutral";
  at: string | null;
  detail: string | null;
  facts: { label: string; value: string | number | boolean }[];
}

export interface Source {
  connector: string;
  key?: string;
  state: "read" | "unread" | "unknown" | "failed";
  problem?: string | null;
  read_at: string | null;
  stale: boolean;
}

export interface Panel extends Listed {
  /** What to say when the tools answered and there is nothing. Null otherwise. */
  empty: string | null;
  links: { key: string; url: string }[];
  sources: Source[];
  /** A `redacted` marker instead, for a caller who may see the entity and not this panel. */
  items: Item[] | { redacted: true };
  total: number;
  /** What stands in the way. For a panel without lines, why it has none. */
  problem?: string | null;
}

export const withheld = (items: Panel["items"]): items is { redacted: true } => !Array.isArray(items);

/** Words from the server that stand alone here. */
export const sentence = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** The reader's own date and time, or the tool's words when they are not a time. */
export function time(at: string) {
  const date = new Date(at);
  return isNaN(date.getTime()) ? at : date.toLocaleString([], { dateStyle: "medium", timeStyle: "short" });
}

/** A fact as the reader would write it: tools send times as text among other facts. */
export const plain = (value: string | number | boolean) =>
  typeof value === "string" && /^\d{4}-\d\d-\d\dT\d\d:\d\d/.test(value) ? time(value) : value;
