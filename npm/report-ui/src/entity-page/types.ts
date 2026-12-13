/** Page specs (entity-pages.md §4) and what every block receives. */
import type { Summary } from "../lib/summary";
import type { RelationshipObservations } from "../lib/entity-relations";
import type { CatalogReport, ReportEntity } from "../types";

/** One block: a one-key map from its name to its parameters. */
export type BlockRef = Record<string, Record<string, unknown>>;

export interface PageSection {
  id: string;
  question?: string;
  layout?: "stack" | "main-side" | "halves" | "thirds";
  collapsed?: boolean;
  blocks?: BlockRef[];
}

export interface PageSpec {
  description?: string;
  extends?: string;
  /** In a resolved page: the template it started from. */
  template?: string;
  sections: PageSection[];
}

/** The entity a page is about, with the report around it. */
export interface BlockContext {
  query?: import("../lib/routes").Query;
  data: CatalogReport;
  summary: Summary;
  id: string;
  kind: string;
  title: string;
  /** A Service whose detail carries runtime code, shown in place of the field list. */
  service?: ReportEntity;
  /** Shared projection when the page places one relation block alongside one field block. */
  relationships?: RelationshipObservations;
}
