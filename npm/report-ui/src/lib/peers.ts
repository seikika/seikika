/**
 * One entity's facts against the rest of its kind: every peer's value, the thresholds the
 * scorecards rating it set on the field, and which way the value improves. The entity page draws
 * these with the kit's `Distribution` and says them with its `standingWords`.
 */
import { standingWords, type Better, type DistributionThreshold } from "@seikika/ui/distribution";
import type { ShownField } from "./kind-display";
import type { ReportData } from "../types";

/** A threshold as a scorecard check states it: `silver` at `entity.unwraps <= 30`. */
export interface FactThreshold extends DistributionThreshold {
  op: "<" | "<=" | ">" | ">=" | "==";
  rule: string;
  card: string;
}

export interface FactPeers {
  /** Every member's value with one, this entity's included: numbers, or a list's item count. */
  values: number[];
  value: number;
  thresholds: FactThreshold[];
  better?: Better;
  /** Whether the direction was declared on the kind's display or read from the checks. */
  betterFrom?: "declared" | "checks";
  words: string;
}

/** A value as a number for comparison: a number itself or a list's length; anything else is not comparable. */
export function asNumber(raw: unknown): number | undefined {
  if (Array.isArray(raw)) return raw.length;
  return typeof raw === "number" && Number.isFinite(raw) ? raw : undefined;
}

const CHECK = /^entity\.([\w.]+?)(\.size\(\))?\s*(<=|>=|<|>|==)\s*(-?\d+(?:\.\d+)?)$/;

/** A check that compares one field with a number, such as `entity.unwraps <= 30`, or null for any other. */
export function simpleCheck(check: string | undefined | null) {
  const m = CHECK.exec((check ?? "").trim());
  return m ? { field: m[1], size: Boolean(m[2]), op: m[3] as FactThreshold["op"], at: Number(m[4]) } : null;
}

/**
 * The thresholds on a field from the scorecards that rate this entity. A scorecard that skips the
 * entity, or a rule it was not judged on, sets none; the same rule is listed once.
 */
export function thresholdsFor(D: ReportData, id: string, field: string): FactThreshold[] {
  const out: FactThreshold[] = [];
  for (const [name, card] of Object.entries(D.scorecards ?? {})) {
    const score = D.scores?.[name]?.[id];
    if (!score || score.level === "skipped") continue;
    for (const [rule, def] of Object.entries(card.rules ?? {})) {
      const c = simpleCheck(def.check);
      const outcome = score.rules?.[rule];
      if (!c || c.field !== field || outcome === undefined || outcome === null) continue;
      if (out.some(t => t.rule === rule)) continue;
      out.push({ at: c.at, op: c.op, level: def.level, rule, card: card.title || name,
        met: outcome === "pass" ? true : outcome === "fail" ? false : undefined });
    }
  }
  return out;
}

/**
 * Which way a field improves, read from its thresholds. Inequalities have to agree. An equality
 * agrees only at the end of the observed range in that direction (`== 100` for a percentage);
 * otherwise it is a target, and the kind has to declare what better means. Only `== 0` checks on
 * values that are never negative read as lower-is-better.
 */
export function inferBetter(thresholds: readonly FactThreshold[], values: readonly number[]): Better | undefined {
  const dirs = new Set(thresholds.filter(t => t.op !== "==").map(t => (t.op.startsWith("<") ? "lower" : "higher") as Better));
  const eqs = thresholds.filter(t => t.op === "==").map(t => t.at);
  if (dirs.size === 1) {
    const d = [...dirs][0];
    const edge = d === "higher" ? Math.max(...values) : Math.min(...values);
    return eqs.every(v => (d === "higher" ? v >= edge : v <= edge)) ? d : undefined;
  }
  if (!dirs.size && eqs.length && eqs.every(v => v === 0) && values.every(v => v >= 0)) return "lower";
  return undefined;
}

/**
 * A fact among the peers of its kind, or null when the entity has no comparable value or no peers
 * to compare. `valueOf` reads a member's field (`fieldValue` in kind-display, which unnests
 * extension fields).
 */
export function factPeers(D: ReportData, id: string, kind: string, fact: ShownField, plural: string, valueOf: (id: string) => unknown): FactPeers | null {
  const value = asNumber(valueOf(id));
  if (value === undefined) return null;
  const values = (D.catalog?.[kind] ?? []).map(p => asNumber(valueOf(p))).filter((v): v is number => v !== undefined);
  if (values.length < 2) return null;
  const thresholds = thresholdsFor(D, id, fact.field);
  const better = fact.better ?? inferBetter(thresholds, values);
  return { values, value, thresholds, better, betterFrom: fact.better ? "declared" : better ? "checks" : undefined,
    words: standingWords(values, value, plural, better) };
}

/** How a kind's members spread across one scorecard's levels, and where this entity stands. */
export interface LevelSpread {
  /** `none` and then the scorecard's levels, lowest first, each with its member count. */
  counts: { level: string; n: number }[];
  /** Members rated, skipped ones left out. */
  total: number;
  ahead: number;
  /** Other members at the same level. */
  level: number;
  words: string;
}

/** The spread of levels on one scorecard (`scores` is `D.scores[card]`), or null when the entity is not rated or rated alone. */
export function levelSpread(scores: Record<string, { level: string }> | undefined, levels: readonly string[], id: string): LevelSpread | null {
  const mine = scores?.[id]?.level;
  if (!scores || !mine || mine === "skipped") return null;
  const order = ["none", ...levels];
  const counts = order.map(level => ({ level, n: 0 }));
  for (const s of Object.values(scores)) {
    const i = order.indexOf(s.level);
    if (i >= 0) counts[i].n++;
  }
  const total = counts.reduce((a, c) => a + c.n, 0);
  const at = order.indexOf(mine);
  if (total < 2 || at < 0) return null;
  const ahead = counts.slice(at + 1).reduce((a, c) => a + c.n, 0);
  const level = counts[at].n - 1;
  return { counts, total, ahead, level, words: spreadWords(ahead, level, total) };
}

function spreadWords(ahead: number, level: number, total: number): string {
  if (ahead) return `${ahead} of ${total} ahead`;
  if (!level) return `ahead of all ${total - 1}`;
  return level + 1 === total ? `same as all ${total}` : `top, with ${level} other${level === 1 ? "" : "s"}`;
}
