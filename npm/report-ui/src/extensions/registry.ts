import type { CatalogExtension, FieldExtension, LayoutExtension } from "./contract";

// Read declaration properties once. A faulty accessor in a reviewed package must not
// interrupt the rest of the catalog or change a selector after conflict resolution.
function registration(entry: unknown): CatalogExtension | undefined {
  if (!entry || typeof entry !== "object") return;
  try {
    const value = entry as Partial<CatalogExtension>;
    const { apiVersion, id, kind, target, mount } = value;
    if (apiVersion !== 1 || typeof id !== "string" || !/^[a-z0-9][a-z0-9.-]*\/[a-z0-9][a-z0-9.-]*$/.test(id) ||
        typeof kind !== "string" || !kind.trim() || typeof mount !== "function") return;
    if (target === "layout") return { apiVersion, id, kind, target, mount: mount.bind(entry) };
    if (target === "field") {
      const field = value.field;
      if (typeof field === "string" && field.trim()) return { apiVersion, id, kind, target, field, mount: mount.bind(entry) };
    }
  } catch {
    // The caller reports invalid entries without reading their properties again.
  }
}

const selector = (entry: CatalogExtension) =>
  JSON.stringify(entry.target === "layout" ? [entry.kind] : [entry.kind, entry.field]);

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
    layout: (kind: string) => lookup.get(JSON.stringify([kind])) as LayoutExtension | undefined,
  };
}
