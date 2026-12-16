import type { CatalogReport, KindField } from "../types";
import type { Directory, Subject } from "./federation-directory";

/** A list in a publisher's field dictionary, with one vote per record per
 * literal value. Only like definitions can share a reading guide. */
export interface FieldGroup {
  kind: string;
  key: string;
  definition: KindField;
  population: Subject[];
  observed: number;
  values: Map<string,Subject[]>;
}

/** Show a publisher's own annotation next to a term. Match a complete
 * label in a visible record and keep the example attributed to that record. */
export function termExample(rows: Subject[], term?: string) {
  if (!term) return;
  for (const row of rows) {
    for (const [key,values] of Object.entries(row.fields)) {
      if (!Array.isArray(values)) continue;
      const line = values.find(v => typeof v === "string" && v.startsWith(term + " · "));
      if (line) return {row,fields:{[key]:[line]}};
    }
  }
}

function dictionary(field: KindField) {
  return JSON.stringify([field.type,field.items,field.description,field.unit,field.values,
    field.definitionSource?.package,field.definitionSource?.version]);
}

export function fieldGroups(data: CatalogReport, index: Directory) {
  const groups: FieldGroup[] = [];
  for (const {kind,rows} of index.inventory) {
    const columns = new Map<string,FieldGroup>();
    const ambiguous = new Set<string>();
    for (const row of rows) {
      // The merged kind can carry the first publisher's prose. Never
      // substitute it for a missing definition from this publication.
      const fields = data.sourceKinds?.[row.source]?.[kind]?.fields;
      for (const [key,definition] of Object.entries(fields ?? {})) {
        const group = columns.get(key);
        if (group && dictionary(group.definition) !== dictionary(definition)) ambiguous.add(key);
        const current = group ?? {kind,key,definition,population:[] as Subject[],observed:0,values:new Map<string,Subject[]>()};
        columns.set(key,current);
        current.population.push(row);
        if (definition.type !== "list" || definition.items !== "string" || !definition.description) continue;
        const raw = row.fields[key];
        if (!Array.isArray(raw)) continue;
        const values = new Set(raw.filter((v): v is string => typeof v === "string" && !!v.trim()));
        if (values.size) current.observed++;
        for (const value of values) {
          // A directory of recurring short terms, not a dump of prose or links.
          if (value.length > 50 || value.includes("://")) continue;
          const matches = current.values.get(value) ?? [];
          matches.push(row);
          current.values.set(value,matches);
        }
      }
    }
    for (const group of columns.values()) {
      if (ambiguous.has(group.key)) continue;
      const repeated = [...group.values].filter(([,items]) => items.length > 1)
        .sort(([a,x],[b,y]) => y.length-x.length || a.localeCompare(b));
      if (repeated.length) groups.push({...group,values:new Map(repeated)});
    }
  }
  return groups.sort((a,b) => b.observed-a.observed || a.key.localeCompare(b.key));
}
