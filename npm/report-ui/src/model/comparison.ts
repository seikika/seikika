import { directInput, count, practices, states, type Practice, type PracticeInput } from "./practices";
import { publications, publicationTrace } from "./subjects";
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
  // Only compare identities already separated by practices(). The same
  // published name and rule key can explain a gap, never establish parity.
  const names = new Map<string, Practice>();
  const identity = (p: Practice, source:string) => JSON.stringify([source,p.name,p.key]);
  for (const {practice:p, shared} of pair.rows) if (!shared) names.set(identity(p,p.items[0].source),p);
  const rows = pair.rows.map(({ practice:p, counts, shared, different }) => {
    const opposite = selected[0][0] === p.items[0].source ? selected[1] : selected[0];
    const other = !shared && names.get(identity(p,opposite[0]));
    const card = p.items[0].card;
    const variant = other ? {
      card:other.items[0].card, side:selected[0][0] === p.items[0].source ? 0 : 1, check:p.rule.check, when:p.when,
      version:data.scorecards[card].standard?.version,
      difference:p.rule.check !== other.rule.check ? "Different checks"
        : p.when !== other.when ? "Different scope"
        : data.scorecards[card].standard?.version !== data.scorecards[other.items[0].card].standard?.version
          ? "Different versions" : "Different definitions",
    } : undefined;
    return { title:p.title, kind:p.kind, card, key:p.key, counts, shared, different, variant };
  });
  const variants = rows.filter(row => row.variant).length;
  const match = card && pair.rows.find(({practice:p}) =>
    p.key === rule && p.items.some(item => item.card === card));
  const active = match ? match.practice : undefined;
  const detail = active && {
    card:active.items[0].card, title:active.title, key:active.key, rule:active.rule,
    description:active.description, when:active.when,
    sides:pair.sources.map(([key,source]) => {
      const items = active.items.filter(item => item.source === key);
      const first = items.length ? directInput(active,items[0]) : undefined;
      const common = first && items.every(item => Object.is(item.fields[first.field],items[0].fields[first.field]))
        ? {field:first.field,value:first.value} : undefined;
      return { key, source, common, total:items.length, counts:count(items), pager:slicePage(items,16,page) };
    }),
  };
  const traces = selected.map(([key]) => publicationTrace(data,key));
  return { sources:pair.sources, traces, variants, shared:pair.shared, different:pair.different, rows, detail };
}
export type Comparison = NonNullable<ReturnType<typeof comparisonPage>>;
