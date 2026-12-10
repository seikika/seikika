import type { CatalogReport } from "../types";
import type { CatalogCell } from "../views/catalog-types";
import { unrunIn } from "./bars";
import { basisCounts } from "./basis";
import { title } from "./rings";
import { unassessedIn } from "./tracks";

/** A score as it appears on an entity card or grid, including evidence that has yet to run. */
export function catalogCell(data: CatalogReport, card: string, id: string, quiet = false): CatalogCell {
  const score = data.scores[card]?.[id];
  const auditFailed = typeof data.entities?.[id]?.fields.auditError === "string";
  const level = score && score.level !== "skipped" && !auditFailed ? score.level : null;
  return {
    name: card, level, quiet,
    unassessed: Boolean(level && unassessedIn(data, card, id)),
    unrun: level ? unrunIn(data.scorecards[card], score) : [],
    sc: title(data, card),
    judged: Boolean(basisCounts(data.scorecards[card]?.rules).judged),
  };
}
