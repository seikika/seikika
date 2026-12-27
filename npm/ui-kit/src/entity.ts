/** A labeled web link shown on an entity page. */
export interface EntityLink {
  /** Text displayed to the reader. */
  label: string;
  /** Destination URL. {@link entityOverview} accepts absolute HTTP and HTTPS links. */
  href: string;
}

/** Data displayed by the `EntityPage` component. */
export interface EntityOverview {
  /** Catalog entity ID, such as `service:checkout`. */
  id: string;
  /** Display label for the kind of entity, such as `Service`. */
  kind: string;
  /** Heading displayed for the entity. */
  title: string;
  /** Optional text below the heading. Omit it when the catalog has no description. */
  description?: string;
  /** Owner's entity ID, such as `group:payments`. */
  owner?: string;
  /** Ownership status supplied by the catalog, if available. */
  ownershipStatus?: string;
  /** Links displayed in order. An empty array hides the link list. */
  links: EntityLink[];
}

const linkFields = {
  repositoryUrl: "Source",
  sourceUrl: "Source",
  docsUrl: "Documentation",
  runbookUrl: "Runbook",
  grafanaUrl: "Grafana",
  dashboardUrl: "Dashboard",
  onCallUrl: "On-call",
  registryUrl: "npm registry",
} as const;

function text(value: unknown): string | undefined {
  return typeof value === "string" && value.trim() ? value.trim() : undefined;
}

function record(value: unknown): Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
    ? value as Record<string, unknown>
    : {};
}

/**
 * Returns a browser-safe absolute HTTP or HTTPS URL without embedded credentials.
 *
 * @param value - A URL from catalog or connector data.
 */
export function safeWebHref(value: unknown): string | undefined {
  const url = text(value);
  if (!url) return;
  try {
    const parsed = new URL(url);
    if ((parsed.protocol === "https:" || parsed.protocol === "http:") && !parsed.username && !parsed.password) {
      return parsed.href;
    }
  } catch {
    // The catalog contains external links; the host supplies internal entity URLs.
  }
}

/**
 * Builds the data displayed by an entity page from catalog fields.
 *
 * The title uses the first nonempty value from `title`, `displayName`, `name`, and `id`.
 * `ownership.owner` takes precedence over `owner`. Explicit `links` come before known
 * URL fields such as `repositoryUrl` and `runbookUrl`. Only absolute HTTP and HTTPS
 * URLs without embedded credentials are included. The first link for each URL wins.
 *
 * @param id - Catalog entity ID, such as `service:checkout`.
 * @param kind - Kind label displayed on the page, such as `Service`.
 * @param fields - Optional catalog fields. Omit them to use the ID as the title.
 */
export function entityOverview(id: string, kind: string, fields: Record<string, unknown> = {}): EntityOverview {
  const ownership = record(fields.ownership);
  const links = new Map<string, EntityLink>();
  const add = (label: unknown, url: unknown) => {
    const href = safeWebHref(url);
    if (href && !links.has(href)) links.set(href, { href, label: text(label) ?? new URL(href).hostname });
  };
  if (Array.isArray(fields.links)) {
    for (const value of fields.links) {
      const link = record(value);
      add(link.title ?? link.label, link.url ?? link.href);
    }
  }
  for (const [field, label] of Object.entries(linkFields)) add(label, fields[field]);
  return {
    id,
    kind,
    title: text(fields.title) ?? text(fields.displayName) ?? text(fields.name) ?? id,
    description: text(fields.description),
    owner: text(ownership.owner) ?? text(fields.owner),
    ownershipStatus: text(ownership.status),
    links: [...links.values()],
  };
}

/**
 * Builds the hosted portal's root-relative entity URL.
 *
 * @param id - An unencoded entity ID. The helper encodes it as one path segment.
 * @returns A path such as `/e/service%3Acheckout`. Supply your own resolver on hosts with other routes.
 * @throws URIError if `id` contains an unpaired UTF-16 surrogate.
 */
export const entityHref = (id: string) => "/e/" + encodeURIComponent(id);

/** A principal as a reader says it: `group:payments` reads "payments", `user:ana` "ana". Other ids stay as they are. */
export function principalLabel(id: string): string {
  const match = /^(?:group|user|team):(.+)$/.exec(id);
  return match ? match[1] : id;
}

/** A field or key name as lower-case words: `deploysPerWeek` → "deploys per week", `ci.coverage` →
 * "ci coverage", `HTTPServer` → "http server". The Rust page text follows the same rule. */
export function words(name: string): string {
  return name.replace(/[._-]+/g, " ").replace(/([a-z0-9])([A-Z])/g, "$1 $2").replace(/([A-Z]+)([A-Z][a-z])/g, "$1 $2").toLowerCase();
}

const ACRONYMS: Record<string, string> = { Api: "API", Cli: "CLI", Json: "JSON", Mcp: "MCP", Sdlc: "SDLC", Ui: "UI", Url: "URL" };

/** A kind without a title of its own as a reader says it: `SdlcLayer` is "SDLC layer". */
export function kindWords(name: string): string {
  const parts = name.match(/OpenSSF|[A-Z]{2,}(?![a-z])|[A-Z][a-z0-9]*|[a-z0-9]+/g) ?? [name];
  return parts.map((word, index) => {
    if (Object.hasOwn(ACRONYMS, word)) return ACRONYMS[word];
    if (word === "OpenSSF" || /^[A-Z]{2,}$/.test(word)) return word;
    return index ? word.toLowerCase() : word;
  }).join(" ");
}

/** An assessment or a finding has no name of its own, so it is called after what it judged: "Crate design of seikika-api". */
export function reviewTitle(id: string, fields: Record<string, unknown>, titleOf: (id: string) => string): string | undefined {
  const { rubric, criterion } = fields;
  const subject = fields.subject ?? fields.entity;
  if (!/^(assessment|finding):/.test(id) || typeof rubric !== "string" || typeof subject !== "string" || !rubric || !subject || subject === id) return undefined;
  const title = words(rubric).replace(/^./, letter => letter.toUpperCase()) + " of " + titleOf(subject);
  return typeof criterion === "string" && criterion ? title + ": " + words(criterion) : title;
}

/**
 * Who can give one approval, in words. A portal writes `user:ann|group:platform` when either may.
 *
 * @param approvers - One entry of a run's `pending_approvers`.
 * @param nameOf - The name of an entity id. A name without a kind is a user's.
 * @returns The names joined with "or".
 */
export function anyOf(approvers: string, nameOf: (id: string) => string): string {
  return [...new Set(approvers.split("|").map(one => one.trim()).filter(Boolean).map(one => nameOf(one.includes(":") ? one : "user:" + one)))].join(" or ");
}

const EARLY = new Set(["experimental", "alpha", "beta", "preview", "development"]);
const LEAVING = new Set(["deprecated", "decommissioned", "retired"]);

/**
 * How a `lifecycle` value stands out among others.
 *
 * @param lifecycle - The value as the catalog has it. Case does not matter.
 * @returns `warning` for something on its way out, `accent` for something not finished yet, and
 * `undefined` for every other value, such as `production`.
 */
export function lifecycleTone(lifecycle: unknown): "warning" | "accent" | undefined {
  const value = typeof lifecycle === "string" ? lifecycle.trim().toLowerCase() : "";
  return LEAVING.has(value) ? "warning" : EARLY.has(value) ? "accent" : undefined;
}
