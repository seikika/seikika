/**
 * The definition a Scorecard or Rule entity stands for, read from the report's own `scorecards`, so
 * its page says what this scorecard or rule is rather than what every scorecard is.
 */
import type { ScorecardDef } from "../types";
import type { BlockContext } from "./types";

type Card = ScorecardDef;

export type Definition =
  | { kind: "scorecard"; name: string; card: Card }
  | { kind: "rule"; name: string; rule: string; card: Card };

export function definitionOf(ctx: Pick<BlockContext, "data" | "id">): Definition | null {
  const detail = ctx.data.metaDetails?.[ctx.id];
  if (!detail || !("name" in detail)) return null;
  const card = ctx.data.scorecards?.[detail.name];
  if (!card) return null;
  if (detail.kind === "Scorecard") return { kind: "scorecard", name: detail.name, card };
  if (detail.kind === "Rule" && card.rules?.[detail.rule]) return { kind: "rule", name: detail.name, rule: detail.rule, card };
  return null;
}
