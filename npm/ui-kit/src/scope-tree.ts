/** One node of a scope hierarchy: an organization, a division, a portal, a repository. */
export interface ScopeNode {
  /** Stable key, unique in the whole tree. */
  value: string;
  /** Visible name. */
  label: string;
  /** Optional count shown beside the name, such as entities in scope. */
  count?: number;
  /** A short note under the name, such as an error reaching that source. */
  note?: string;
  /** Nested scopes. Omit, or leave empty, for a leaf. */
  children?: ScopeNode[];
}

/**
 * Keep nodes whose label matches `query`, with their ancestors so the path stays readable.
 * Children of a matching node are kept whole.
 */
export function filterScopes(nodes: readonly ScopeNode[], query: string): ScopeNode[] {
  const q = query.trim().toLowerCase();
  if (!q) return nodes.slice();
  const out: ScopeNode[] = [];
  for (const node of nodes) {
    if (node.label.toLowerCase().includes(q)) out.push(node);
    else {
      const children = filterScopes(node.children ?? [], q);
      if (children.length) out.push({ ...node, children });
    }
  }
  return out;
}

/** Values of every ancestor of `value`, outermost first. Empty when the value is a root or absent. */
export function ancestorsOf(nodes: readonly ScopeNode[], value: string, path: string[] = []): string[] | undefined {
  for (const node of nodes) {
    if (node.value === value) return path;
    const found = ancestorsOf(node.children ?? [], value, [...path, node.value]);
    if (found) return found;
  }
  return undefined;
}

/** Number of nodes in the tree. */
export function countScopes(nodes: readonly ScopeNode[]): number {
  return nodes.reduce((sum, node) => sum + 1 + countScopes(node.children ?? []), 0);
}
