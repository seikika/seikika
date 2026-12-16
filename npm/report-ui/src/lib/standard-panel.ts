import type { Query } from "./routes";
import type { Definition } from "../entity-page/definition";
import type { CatalogReport } from "../types";
import type { PageSpec } from "../entity-page/types";
import type { InjectionKey, Ref } from "vue";

export const panels = ["definition","results","quality"] as const;
export type Panel = typeof panels[number];

export function selectedPanel(query?: Query): Panel {
  return panels.find(key => key === query?.panel) ?? "results";
}

// Scorecard filters use replaceState, so the route passed by the host can
// lag behind the address bar. Share the current selection with this page only.
export const standardFilters: InjectionKey<Ref<Query | undefined>> = Symbol("standardFilters");

export function panelRoute(path: string, query: Query, panel: Panel) {
  const params = new URLSearchParams();
  for (const [key,value] of Object.entries(query)) {
    if (key !== "panel" && value !== undefined) params.set(key,value);
  }
  if (panel !== "results") params.set("panel",panel);
  return params.size ? path + "?" + params : path;
}

// Partition the built-in model template. Keep custom sections, actions and
// connections reachable. Extension layouts still control their own sections.
export function modelSections(spec: PageSpec, panel: Panel): PageSpec {
  return { ...spec, sections:spec.sections.filter(section => {
    if (section.id === "what") return panel === "definition";
    if (section.id === "better" || section.id === "good") return panel === "quality";
    return panel === "results";
  }).map(section => {
    if (section.id === "what") return { ...section, layout:"stack" as const };
    if (section.id === "fields" && section.collapsed === undefined) return { ...section, collapsed:true };
    return section;
  }) };
}

export function origin(data: CatalogReport, def: Definition) {
  const key = data.itemSources?.[def.name] ?? "local";
  const source = data.sources?.[key];
  const publisher = source?.title ?? (key === "local" ? data.portal : key);
  const shared = Object.values(data.sharedStandards ?? {}).find(s => s.scorecards.includes(def.name));
  const standard = def.card.standard ?? shared;
  return { key, publisher, standard, name:data.publishedCards?.[def.name]?.name ?? def.name };
}

// The catalog's "tested" flag can mean just one expectation. Report gaps only
// when the snapshot identifies the relevant rule set or fixture levels.
export function testGaps(data: CatalogReport, id: string | undefined, def?: Definition | null) {
  const fields = id && data.entities?.[id]?.fields;
  if (!fields || def?.kind !== "scorecard") return "";
  const notes: string[] = [];
  const rules = Object.keys(def.card.rules);
  if (Array.isArray(fields.untestedRules) && fields.untestedRules.length) {
    const open = new Set(fields.untestedRules);
    if ([...open].every(key => rules.includes(key))) {
      notes.push(open.size + " of " + rules.length + (rules.length === 1 ? " rule" : " rules") + " without test expectations.");
    }
  }
  const reached = fields.fixtureRealLevels;
  if (Array.isArray(reached) && reached.every(level => def.card.levels.includes(level))) {
    const missing = def.card.levels.filter(level => !reached.includes(level));
    if (missing.length) notes.push("No fixture reaches " + missing.join(" or ") + ".");
  }
  return notes.join(" ");
}
