import type { ReportData } from "../types";
import { entityLabel } from "../model/subjects";
import { entitySourceKeys } from "./federation";

/**
 * Entities of these kinds that match what the reader typed, from the catalog the page already
 * holds, so nobody is offered one they may not see. An action of another portal gets that portal's
 * entities, by the ids it knows them by.
 */
export function entitySuggestions(data: ReportData, kinds: string[], text: string, source = "local", limit = 50): { id: string; label: string }[] {
  const wanted = text.trim().toLowerCase();
  const found = kinds.flatMap(kind => data.catalog[kind] ?? []).flatMap(id => {
    const sources = entitySourceKeys(data, id);
    if (sources.length && !sources.includes(source)) return [];
    const observed = data.entitySources?.[id]?.source === source ? data.entitySources[id]
      : data.entityObservations?.[id]?.find(item => item.source === source);
    const own = observed?.original ?? id;
    const label = entityLabel(data, id);
    const at = Math.min(...[own.toLowerCase(), label.toLowerCase()].map(name => name.indexOf(wanted)).filter(place => place >= 0));
    return Number.isFinite(at) ? [{ id: own, label, rank: [own, label].some(name => name.toLowerCase() === wanted) ? 0 : at === 0 ? 1 : 2 }] : [];
  });
  // An entity with this very id or name comes first, then names that start with the text.
  return found.sort((a, b) => a.rank - b.rank || a.label.localeCompare(b.label) || a.id.localeCompare(b.id))
    .slice(0, limit).map(({ id, label }) => ({ id, label }));
}

/**
 * The id to send for what the reader typed: that of the one entity with this id, name or last part
 * of an id. The text stays as it is when no entity or more than one is called that.
 */
export function entityTyped(suggestions: { id: string; label: string }[], text: string): string {
  const wanted = text.trim().toLowerCase();
  if (!wanted || suggestions.some(item => item.id === text.trim())) return text.trim();
  const named = suggestions.filter(({ id, label }) => [id, label, id.split(/[:/]/).at(-1) ?? id].some(name => name.toLowerCase() === wanted));
  return named.length === 1 ? named[0]!.id : text.trim();
}
