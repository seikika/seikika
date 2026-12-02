/** One property filter shown as a chip on the catalog grid. */
export interface PropertyFilter {
  field: string;
  key?: string;
  value: string;
}

/**
 * Append one property filter, show that path, then clear the path on a later turn.
 * The clear touches only the selection, so a second filter committed before the
 * turn runs is kept.
 */
export function commitCascadeFilter(
  filters: readonly PropertyFilter[],
  paths: readonly (readonly string[])[],
  resolve: (field: string, key: string) => { label: string } | undefined,
  setFilters: (filters: PropertyFilter[]) => void,
  setSelection: (selection: string[][]) => void,
  afterTick: (run: () => void) => void,
): void {
  const path = paths[0];
  if (!path || path.length < 2) return;
  const field = path[0];
  const key = path[1];
  if (field === undefined || key === undefined) return;
  const choice = resolve(field, key);
  if (!choice || filters.some(filter => filter.field === field)) return;
  setFilters([...filters, { field, key, value: choice.label }]);
  setSelection([path.slice()]);
  afterTick(() => setSelection([]));
}
