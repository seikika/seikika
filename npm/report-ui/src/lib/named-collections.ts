import type { CatalogCollection, CatalogReport } from "../types";
import type { CatalogCell, KindRow } from "../views/catalog-types";
import { kindDisplay, fieldLabel, fieldValue, type ShownField } from "./kind-display";
import { catalogEntityPath } from "./routes";
import { hrefTo } from "./nav";
import { catalogCell } from "./catalog-cell";
import { shortId, title } from "./rings";
import { countsFor } from "./roles";

/** A mixed roster keeps concrete kind, card facts and concrete detail address on each row. */
export interface CollectionRow extends KindRow {
  kind: string;
  facts: ShownField[];
}

/** The publishing portal owns the display of its collections in a federated report. */
export function collectionDefinitions(data: CatalogReport, collection: CatalogCollection) {
  return data.sourceKinds?.[data.itemSources?.[collection.name] ?? "local"] ?? data.kinds;
}

/** Only visible entities in this collection's concrete kinds may become rows. Unknown IDs in an old or incomplete publication stay out. */
export function collectionRows(data: CatalogReport, collection: CatalogCollection): CollectionRow[] {
  const wanted = new Set(collection.members);
  const rows: CollectionRow[] = [];
  const source = data.itemSources?.[collection.name] ?? "local";
  const definitions = collectionDefinitions(data, collection);
  const scoped = { ...data, kinds: definitions };
  const scores = new Map<string, CatalogCell[]>();
  const cards = Object.keys(data.scorecards).sort((a, b) => title(data, a).localeCompare(title(data, b), "en"));
  for (const card of cards) {
    for (const id of Object.keys(data.scores[card] ?? {})) {
      if (!wanted.has(id)) continue;
      const cell = catalogCell(data, card, id);
      if (!cell.level) continue;
      const cells = scores.get(id) ?? [];
      cells.push(cell);
      scores.set(id, cells);
    }
  }
  for (const kind of collection.kinds) {
    const display = kindDisplay(scoped, kind);
    const onSide = new Set(cards.filter(card => countsFor(data, kind, card)));
    for (const id of data.catalog[kind] ?? []) {
      if (!wanted.delete(id)) continue;
      const observation = data.entityObservations?.[id]?.find(item => item.source === source);
      const fields = observation
        ? { ...observation.detail?.fields, ...observation.overview }
        : { ...data.entities?.[id]?.fields, ...data.entityOverview?.[id] };
      const summary = fieldValue(fields, display.summary);
      const name = [fields.title, fields.displayName, fields.name].find(value => typeof value === "string" && value.length);
      const override = collection.cardFacts?.[id];
      const facts = override ? override.map(field => display.fields.find(f => f.field === field)
        ?? { field, label: fieldLabel(field), type: definitions?.[kind]?.fields?.[field]?.type ?? "string", featured: true }) : display.facts;
      rows.push({
        kind, id, name: typeof name === "string" ? name : shortId(observation?.original ?? data.entitySources?.[id]?.original ?? id), facts,
        href: hrefTo(catalogEntityPath(data, id)), fields, summary: typeof summary === "string" ? summary : "", cells: (scores.get(id) ?? []).filter(cell => onSide.has(cell.name)), rank: 0,
      });
    }
  }
  return rows.sort((a, b) => a.name.localeCompare(b.name, "en") || a.id.localeCompare(b.id, "en"));
}
