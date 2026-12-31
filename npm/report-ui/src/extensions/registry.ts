import type { BlockExtension, CatalogExtension, FieldExtension, PageExtension, PortalPageExtension } from "./contract";

const identity = /^[a-z0-9][a-z0-9.-]*\/[a-z0-9][a-z0-9.-]*$/;
const text = (value: unknown): value is string => typeof value === "string" && value.trim() !== "";

/** A version 2 declaration: a block (any kind, or one), a kind's page or a page of the portal's own. */
function v2(value: { target?: unknown; kind?: unknown }, id: string, mount: (...args: never[]) => unknown): CatalogExtension | undefined {
  const { target, kind } = value;
  if (target === "portal-page") return { apiVersion: 2, id, target, mount: mount.bind(value) as PortalPageExtension["mount"] };
  if (target === "page" && text(kind)) return { apiVersion: 2, id, kind, target, mount: mount.bind(value) as PageExtension["mount"] };
  if (target !== "block" || (kind !== undefined && !text(kind))) return;
  const requires = (value as Partial<BlockExtension>).requires;
  if (requires !== undefined && !(Array.isArray(requires) && requires.every(path => typeof path === "string" && /^fields\.[\w-]+$/.test(path)))) return;
  return { apiVersion: 2, id, target, ...(kind ? { kind } : {}), ...(requires ? { requires: [...requires] } : {}), mount: mount.bind(value) as BlockExtension["mount"] };
}

// Read declaration properties once. A faulty accessor in a reviewed package must not
// interrupt the rest of the catalog or change a selector after conflict resolution.
function registration(entry: unknown): CatalogExtension | undefined {
  if (!entry || typeof entry !== "object") return;
  try {
    const value = entry as Partial<CatalogExtension>;
    const { apiVersion, id, target, mount } = value;
    if (typeof id !== "string" || !identity.test(id) || typeof mount !== "function") return;
    if (apiVersion === 2) return v2(value, id, mount);
    if (apiVersion !== 1) return;
    const { kind } = value;
    if (typeof kind !== "string" || !kind.trim()) return;
    if (target === "layout") return { apiVersion, id, kind, target, mount: mount.bind(entry) };
    if (target === "field") {
      const field = value.field;
      if (typeof field === "string" && field.trim()) return { apiVersion, id, kind, target, field, mount: mount.bind(entry) };
    }
  } catch {
    // The caller reports invalid entries without reading their properties again.
  }
}

// A layout and a page both own a kind's body, so they share a selector and conflict. A block is
// placed by its id, in a selector of its own shape so it never meets a field's, and so is a portal page.
const selector = (entry: CatalogExtension) => JSON.stringify(
  entry.target === "layout" || entry.target === "page" ? [entry.kind]
    : entry.target === "block" ? { block: entry.id }
    : entry.target === "portal-page" ? { page: entry.id } : [entry.kind, entry.field]);

export function createCatalogRegistry(entries: unknown) {
  const lookup = new Map<string, CatalogExtension>();
  const ids = new Map<string, number>();
  const selectors = new Map<string, number>();
  const candidates = Array.isArray(entries) ? entries.map(registration).filter(entry => entry !== undefined) : [];
  if (entries != null && (!Array.isArray(entries) || candidates.length !== entries.length)) {
    console.warn("Ignoring invalid Seikika catalog extension registration.");
  }
  for (const entry of candidates) {
    const key = selector(entry);
    ids.set(entry.id, (ids.get(entry.id) ?? 0) + 1);
    selectors.set(key, (selectors.get(key) ?? 0) + 1);
  }
  for (const entry of candidates) {
    const key = selector(entry);
    if (ids.get(entry.id) !== 1 || selectors.get(key) !== 1) {
      console.warn("Ignoring conflicting Seikika catalog extension:", entry.id);
    } else lookup.set(key, entry);
  }
  return {
    field: (kind: string, name: string) => lookup.get(JSON.stringify([kind, name])) as FieldExtension | undefined,
    layout: (kind: string) => {
      const entry = lookup.get(JSON.stringify([kind]));
      return entry?.target === "layout" ? entry : undefined;
    },
    page: (kind: string) => {
      const entry = lookup.get(JSON.stringify([kind]));
      return entry?.target === "page" ? entry : undefined;
    },
    /** The page of the portal's own that a `page:<name>` mount names. */
    portalPage: (id: string) => lookup.get(JSON.stringify({ page: id })) as PortalPageExtension | undefined,
    /** Whether a block has this id, for any kind. */
    has: (id: string) => lookup.has(JSON.stringify({ block: id })),
    /** The block a page spec names, when it may appear on this kind. */
    block: (id: string, kind: string) => {
      const entry = lookup.get(JSON.stringify({ block: id })) as BlockExtension | undefined;
      return entry && (entry.kind === undefined || entry.kind === kind) ? entry : undefined;
    },
  };
}
