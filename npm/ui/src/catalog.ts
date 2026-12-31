import type { ReportData } from "@seikika/astro-report/types";
import { kindWords, principalLabel, reviewTitle, words } from "@seikika/ui/entity";
import { kindRole } from "@seikika/ui/standard-role";

const text = (value: unknown) => typeof value === "string" && value.trim() ? value.trim() : undefined;

/** `crate:api` as `api`. Pages show the kind beside the name. */
function withoutKind(id: string): string {
  const said = principalLabel(id);
  return said === id ? id.slice(id.indexOf(":") + 1) || id : said;
}

/** An entity's fields as the displayed snapshot has them. */
export function fieldsOf(data: ReportData, id: string): Record<string, unknown> {
  return { ...data.entities?.[id]?.fields, ...data.entityOverview?.[id] };
}

/** An entity as readers know it: its title or name, else its id without the kind. */
export function titleOf(data: ReportData, id: string): string {
  const fields = fieldsOf(data, id);
  return text(fields.title) ?? text(fields.displayName) ?? text(fields.name) ?? reviewTitle(id, fields, subject => titleOf(data, subject)) ?? withoutKind(data.entitySources?.[id]?.original ?? id);
}

/** A kind as the portal titles it, or its name in words while the report has not arrived. */
export function kindTitle(data: ReportData | null | undefined, kind: string): string {
  return data?.kinds?.[kind]?.title ?? kindWords(kind);
}

/** Whoever owns an entity by its own fields. The core names a kind's or the portal's owner when nobody is named. */
export function ownerOf(data: ReportData, id: string): string | undefined {
  const owner = data.views?.[id]?.owner;
  return owner && (owner.source === "ownership" || owner.source === "owner") ? owner.owner ?? undefined : undefined;
}

/** Who answers for an entity, as its own page says it: its owner, else its kind's or the portal's. */
export function answersFor(data: ReportData, id: string): string | undefined {
  return data.views?.[id]?.owner?.owner ?? undefined;
}

/** Whether a kind belongs in the catalog people browse, rather than to the portal's own model. */
export function browsable(data: ReportData, kind: string): boolean {
  return kind === "Group" || kind === "User" || kindRole(kind, data.kinds) !== "meta";
}

/** What most readers look for by name. Teams, systems and databases often share the name and come after. */
const WORKED_ON = new Set(["Component", "Service"]);

export interface Match { id: string; title: string; kind: string; detail: string }

/** How well a name answers a search: lower is better, and nothing when it does not. */
export function rank(term: string, title: string, id: string, description: string): number | undefined {
  const name = title.toLowerCase();
  const slug = id.toLowerCase();
  if (name === term || slug.split(/[:/]/).pop() === term) return 0;
  if (name.startsWith(term)) return 1;
  // A file below `crates/api/` is not what somebody means who types "api", but `src/api.rs` may be.
  if ((name.includes(" ") ? name : name.split("/").pop()!).split(/[\s/_-]+/).some(word => word.startsWith(term))) return 2;
  if (name.includes(term) || slug.includes(term)) return 3;
  const parts = term.split(/\s+/);
  const all = name + " " + slug + " " + description.toLowerCase();
  return parts.every(word => all.includes(word)) ? 4 : undefined;
}

/**
 * The entities whose name, id or description answers a search, best first. A short list holds at most three of
 * one kind while other kinds match, so that a team or a system with the same name is not pushed out.
 */
export function findEntities(data: ReportData, query: string, limit: number, within?: ReadonlySet<string> | null): Match[] {
  const all = allMatches(data, query, within);
  const held = new Map<string, number>();
  const few = all.filter(match => {
    const count = (held.get(match.kind) ?? 0) + 1;
    held.set(match.kind, count);
    return count <= 3;
  });
  const kept = new Set([...new Set([...few, ...all])].slice(0, limit));
  return all.filter(match => kept.has(match));
}

/** Every entity that answers a search, best first. */
export function allMatches(data: ReportData, query: string, within?: ReadonlySet<string> | null): Match[] {
  const term = query.trim().toLowerCase();
  if (!term) return [];
  const found: (Match & { rank: number; work: number })[] = [];
  for (const [kind, ids] of Object.entries(data.catalog)) {
    const last = browsable(data, kind) ? 0 : 10;
    for (const id of ids) {
      if (within && !within.has(id)) continue;
      const fields = fieldsOf(data, id);
      const title = titleOf(data, id);
      const at = rank(term, title, data.entitySources?.[id]?.original ?? id, text(fields.description) ?? "");
      if (at === undefined) continue;
      const owner = ownerOf(data, id);
      found.push({ id, title, kind: kindTitle(data, kind), detail: text(fields.description) ?? (owner ? "owned by " + titleOf(data, owner) : ""), rank: at + last, work: WORKED_ON.has(kind) ? 0 : 1 });
    }
  }
  return found.sort((a, b) => a.rank - b.rank || a.work - b.work || a.title.length - b.title.length || a.title.localeCompare(b.title));
}

/** Words that say something is wanted, without saying what. */
const WISH = new Set(["new", "create", "request", "add", "make", "start", "order", "set", "up", "get"]);
const FILLER = new Set(["a", "an", "the", "i", "to", "for", "how", "do", "can", "want", "need", "my", "me", "of"]);

export interface ActionMatch { id: string; title: string; detail: string; href: string; /** The search asks for something to be made, so this is a better answer than a name. */ wished: boolean }

/** The actions a search asks for: "create a new service" finds `create-service`, and so does "new service". */
export function findActions(data: ReportData, query: string, limit = 3): ActionMatch[] {
  const asked = query.trim().toLowerCase().split(/[\s/_-]+/).filter(word => word && !FILLER.has(word));
  const what = asked.filter(word => !WISH.has(word));
  if (!asked.length) return [];
  return (data.actions ?? []).flatMap(action => {
    const said = words(action.name);
    const own = said.toLowerCase().split(" ");
    const named = (word: string) => own.some(part => part.startsWith(word));
    // With nothing but a wish, as in "create", the wish itself has to be in the name.
    if (!(what.length ? what : asked).every(named)) return [];
    return [{ id: action.catalogId ?? action.name, title: said.charAt(0).toUpperCase() + said.slice(1), detail: text(action.description) ?? "",
      href: action.catalogId ? "#action/" + encodeURIComponent(action.catalogId) : "#actions", wished: what.length < asked.length }];
  }).slice(0, limit);
}

export interface MissingReference { id: string; label: string }

/**
 * What an entity names that the catalog does not hold: its owner, and the targets of its references and
 * relations. The caller may be unable to see one of them, which reads the same as its absence.
 */
export function missingReferences(data: ReportData, id: string): MissingReference[] {
  const kind = Object.entries(data.catalog).find(([, ids]) => ids.includes(id))?.[0];
  return kind && !data.sources ? missingFrom(data, kind, id, new Set(Object.values(data.catalog).flat())) : [];
}

/** Every entity that names something the catalog does not hold. */
export function brokenEntities(data: ReportData): { id: string; title: string; missing: MissingReference[] }[] {
  if (data.sources) return [];
  const known = new Set(Object.values(data.catalog).flat());
  return Object.entries(data.catalog).filter(([kind]) => browsable(data, kind))
    .flatMap(([kind, ids]) => ids.map(id => ({ id, title: titleOf(data, id), missing: missingFrom(data, kind, id, known) })))
    .filter(entity => entity.missing.length);
}

function missingFrom(data: ReportData, kind: string, id: string, known: ReadonlySet<string>): MissingReference[] {
  const fields = data.entities?.[id]?.fields ?? {};
  const definition = data.kinds?.[kind];
  const missing: MissingReference[] = [];
  const owner = ownerOf(data, id);
  // A portal with no groups in its catalog has nothing to check an owner against.
  if (owner && data.catalog.Group?.length && !known.has(owner)) missing.push({ id: owner, label: "Owner" });
  for (const [name, field] of Object.entries(definition?.fields ?? {})) {
    if (field.type !== "ref" && !definition?.relations?.[name]) continue;
    const value = fields[name];
    for (const target of Array.isArray(value) ? value : [value]) {
      if (typeof target === "string" && target.includes(":") && !known.has(target) && !missing.some(item => item.id === target)) {
        const label = definition?.display?.relations?.[name];
        missing.push({ id: target, label: typeof label === "string" ? label : name.charAt(0).toUpperCase() + name.slice(1).replace(/([A-Z])/g, (letter) => " " + letter.toLowerCase()) });
      }
    }
  }
  return missing;
}

/** How long ago something happened, in the reader's words. */
export function ago(at: string, now = Date.now()): string {
  const seconds = Math.max(0, (now - new Date(at).getTime()) / 1000);
  if (seconds < 60) return "less than a minute ago";
  const [size, unit] = seconds < 3600 ? [60, "minute"] : seconds < 86_400 ? [3600, "hour"] : [86_400, "day"];
  const count = Math.floor(seconds / size);
  return `${count} ${unit}${count === 1 ? "" : "s"} ago`;
}
