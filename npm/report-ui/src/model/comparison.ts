import { count, practices, states, type Practice, type PracticeInput } from "./practices";
import { publications } from "./subjects";
import { slicePage } from "./page";

type Sources = ReturnType<typeof publications>;
type Selection = { left?: string; right?: string; scope?: string; card?: string; rule?: string; page?: string };

function selectPair(sources: Sources, left?: string, right?: string) {
  if (!left || !right || left === right) return;
  const [a,b] = [left,right].map(key => sources.find(([id]) => id === key));
  if (!a || !b || a[1].error || b[1].error) return;
  return [a,b];
}

// Practice groups already separate definitions and versions.
export function comparePublications(index: { sources: Sources; groups: Practice[] }, left?: string, right?: string) {
  const selected = selectPair(index.sources,left,right);
  if (!selected) return;
  return compareGroups(selected,index.groups);
}

function compareGroups(selected: Sources, groups: Practice[]) {
  const rows = groups.flatMap(group => {
    const sides = selected.map(([key]) => group.items.filter(r => r.source === key));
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
  return { sources:selected, rows, shared, different:rows.filter(row => row.different).length };
}

/** Keep complete counts, and return evidence only on the requested detail page.
 * Input must already be authorized. A source filter is never an access check. */
export function comparisonPage(data: PracticeInput, query: Selection) {
  const { left, right, scope, card, rule, page } = query;
  const selected = selectPair(publications(data,scope),left,right);
  if (!selected) return;
  const groups = practices(data,new Set(selected.map(([id]) => id)));
  const pair = compareGroups(selected,groups);
  const rows = pair.rows.map(({ practice, counts, shared, different }) => ({
    title:practice.title, kind:practice.kind, card:practice.items[0].card, key:practice.key,
    counts, shared, different,
  }));
  const match = card && pair.rows.find(({practice:p}) =>
    p.key === rule && p.items.some(item => item.card === card));
  const active = match ? match.practice : undefined;
  const detail = active && {
    card:active.items[0].card, title:active.title, key:active.key, rule:active.rule,
    description:active.description, when:active.when,
    sides:pair.sources.map(([key,source]) => {
      const items = active.items.filter(item => item.source === key);
      return { key, source, total:items.length, counts:count(items), pager:slicePage(items,16,page) };
    }),
  };
  return { sources:pair.sources, shared:pair.shared, different:pair.different, rows, detail };
}
export type Comparison = NonNullable<ReturnType<typeof comparisonPage>>;
