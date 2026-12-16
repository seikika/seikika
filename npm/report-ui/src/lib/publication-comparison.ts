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
