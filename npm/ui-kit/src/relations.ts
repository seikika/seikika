/** A row in a disclosure table. Use a stable, occurrence-specific key for each path. */
export interface RelationRow {
  /** Unique occurrence key within the table. */
  key: string;
  /** Text displayed for this row or neighboring entity. */
  label: string;
  /** Optional drill-down URL for a visible destination. */
  href?: string;
  /** Secondary text such as the source or reference state. */
  context?: string;
  /** Value for the numeric column. */
  count?: number;
  /** Chronological counts in equally spaced bins. */
  series?: number[];
  /** Direct descendants in display order. */
  children?: RelationRow[];
}

/** One projected edge incident to the selected entity. An unresolved target has no href. */
export interface RelationEdge {
  /** Whether the edge enters or leaves the subject. */
  direction: "incoming" | "outgoing";
  /** Operator-defined edge name. */
  relation: string;
  /** Stable identity of the neighbor. */
  id: string;
  /** Text displayed for this row or neighboring entity. */
  label: string;
  /** Optional drill-down URL for a visible destination. */
  href?: string;
}
