import type { RelationRow } from "./relations";

/** A named graph node with a stable identity and optional drill-down destination. */
export interface HierarchyNode {
  /** Stable identifier used by edge endpoints. */
  id: string;
  /** Human-readable name. */
  label: string;
  /** Optional destination for a visible entity. */
  href?: string;
}

/** Project one directed relation to a disclosure table. Show further visits as references.
 * Each node expands once, including components made entirely of cycles. */
export function relationHierarchy(nodes: HierarchyNode[], edges: { parent: string; child: string }[]): RelationRow[] {
  const byId = new Map(nodes.map(node => [node.id, node]));
  const children = new Map<string, Set<string>>();
  const parents = new Set<string>();
  for (const { parent, child } of edges) {
    if (!byId.has(parent) || !byId.has(child)) continue;
    if (!children.has(parent)) children.set(parent, new Set());
    children.get(parent)!.add(child);
    parents.add(child);
  }
  const visited = new Set<string>();
  const result: RelationRow[] = [];
  const sorted = nodes.map(node => node.id).sort();
  for (const root of [...sorted.filter(id => !parents.has(id)), ...sorted]) {
    if (visited.has(root) || !children.has(root) && !parents.has(root)) continue;
    const pending = [{ id: root, parent: "", into: result }];
    while (pending.length) {
      const { id, parent, into } = pending.pop()!;
      const node = byId.get(id)!;
      const row: RelationRow = { key: JSON.stringify([parent, id]), label: node.label, href: node.href };
      into.push(row);
      if (visited.has(id)) { row.context = "Reference"; continue; }
      visited.add(id);
      const next = [...children.get(id) ?? []].sort().reverse();
      if (next.length) {
        row.children = []; row.count = next.length;
        for (const child of next) pending.push({ id: child, parent: id, into: row.children });
      }
    }
  }
  return result;
}
