import { count, link, type Directory } from "./federation-directory";
import { states, type Practice } from "./practices";

export const chooseSource = (left = "", scope = "") =>
  link("overview", { view:"sources", scope, left });
export const compareSources = (left: string, right: string, scope = "") =>
  link("overview", { view:"practices", scope, left, right });

// The directory has already separated definitions and versions. Pair only
// observations from the very same group, including multiple results per source.
export function comparePublications(index: Pick<Directory,"sources"|"groups">, left?: string, right?: string) {
  if (!left || !right || left === right) return;
  const publications = [left,right].map(key => index.sources.find(([id]) => id === key));
  const [a,b] = publications;
  if (!a || !b || a[1].error || b[1].error) return;
  const rows = index.groups.flatMap(group => {
    const sides = [left,right].map(key => group.items.filter(r => r.source === key));
    const items = sides.flat();
    if (!items.length) return [];
    const counts = sides.map(count);
    const shared = sides.every(side => side.length);
    const different = shared && states.some(state => counts[0][state] !== counts[1][state]);
    const publishers = new Set(items.map(r => r.source));
    const practice: Practice = { ...group, items, publishers, counts:count(items) };
    return [{ practice, counts, shared, different }];
  }).sort((x,y) => Number(y.different)-Number(x.different) || Number(y.shared)-Number(x.shared)
    || x.practice.title.localeCompare(y.practice.title));
  const shared = rows.filter(row => row.shared).length;
  return { sources:[a,b], rows, shared, different:rows.filter(row => row.different).length };
}

// Only summarize outcomes as checks when each publisher has one result per
// check. For a collection of records a difference can be purely in volume.
export function pairSummary(pair: NonNullable<ReturnType<typeof comparePublications>>, names:string[]) {
  const lines = new Map<string,number>();
  if (pair.rows.some(row => row.shared && row.practice.items.length !== 2)) return;
  for (const {practice,shared} of pair.rows) {
    const [a,b] = practice.items;
    if (!shared) {
      if (b) return;
      const label = "only from " + names[a.source === pair.sources[0][0] ? 0 : 1];
      lines.set(label,(lines.get(label) ?? 0)+1);
      continue;
    }
    const describe = (item: typeof a) => ({pass:"passed",fail:"failed",skipped:"skipped",unknown:"unknown"})[item.state];
    const label = a.state === b.state ? describe(a) + " on both sides"
      : describe(a) + " for " + names[0] + " and " + describe(b) + " for " + names[1];
    lines.set(label,(lines.get(label) ?? 0)+1);
  }
  if (lines.size > 4) return;
  return [...lines].map(([label,n]) => n + " " + label);
}
