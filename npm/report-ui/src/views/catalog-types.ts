/** One scorecard's cell in a catalog row: the level, and whether it may not hold. */
export interface CatalogCell {
  name: string;
  level: string | null;
  unassessed: boolean;
  unrun: string[];
  /** The column header already says every level in it is provisional. */
  quiet: boolean;
  /** The scorecard's title, for the cell's `data-sc`. */
  sc: string;
  judged: boolean;
}

/** One entity's row in a kind's catalog list. */
export interface CatalogRow {
  id: string;
  short: string;
  cells: CatalogCell[];
  /** The levels as one sentence for a screen reader, or "" when no column rates the entity. */
  spoken: string;
  /** Rows with the same signature draw the same cells. */
  sig: string;
}

/** One entity of a kind, ready for a card or a grid row. */
export interface KindRow {
  id: string;
  name: string;
  href: string;
  /** The display summary field, or "". */
  summary: string;
  fields: Record<string, unknown>;
  cells: CatalogCell[];
  /** The entity's weakest level across the scorecards that rate it; unset when none has scored it. */
  lowest?: string;
  /** Larger is further behind. */
  rank: number;
  /** In a federated report: every source the entity came from, as readers see it. */
  source?: string;
  /** In a federated report: the source the entity is listed under. */
  sourceKey?: string;
}
