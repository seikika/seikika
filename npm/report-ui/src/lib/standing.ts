/**
 * How an entity stands on its scorecards, in four outcome words and one sentence. The standings
 * and next-steps blocks share it, so a check reads the same in the ladder, the summary row and the
 * fix list: it passes, fails, didn't run, or awaits an agent's review.
 */
import type { ReportData, Score, ScorecardDef } from "../types";
import { unrunIn } from "./bars";
import { basisOf } from "./basis";
import { evidenceItems, noReviewYet } from "./entity-scores";
import { ownLevel } from "./levels";
import { ruleTitleOf } from "./rules";
import { isPassing } from "./status";
import type { Summary } from "./summary";
import { unassessedIn } from "./tracks";
import { andList, plural } from "./words";

/** A check's outcome on one entity. A check that didn't run, or that no agent has reviewed, is neither a pass nor a fail. */
export type Outcome = "pass" | "fail" | "unrun" | "review";

export const OUTCOME_WORDS: Record<Outcome, string> = { pass: "passes", fail: "fails", unrun: "didn't run", review: "awaiting review" };

/** One rule's outcome, or null for a rule that does not apply (`skipped`). `unjudged`: no agent has assessed the entity on this scorecard. */
export function outcomeOf(sc: ScorecardDef, score: Score, rule: string, unjudged: boolean): Outcome | null {
  const o = score.rules?.[rule];
  if (o == null || o === "skipped") return null;
  if (o === "unknown") return "unrun";
  const def = sc.rules?.[rule];
  if (basisOf(def) === "judged" && ((unjudged && isPassing(o)) || noReviewYet(def, evidenceItems(score, rule)))) return "review";
  return isPassing(o) ? "pass" : "fail";
}

export interface Rung {
  /** The level as the scorecard names it, or "" for rules outside its ladder. */
  level: string;
  rules: { rule: string; title: string; outcome: Outcome; basis: "measured" | "judged" }[];
  count: Record<Outcome, number>;
}

/** The scorecard's ladder for one entity: each level with its checks, lowest first. Rules outside the ladder come last. */
export function ladderOf(sc: ScorecardDef, score: Score, unjudged: boolean): Rung[] {
  const levels = sc.levels || [];
  const rungs: Rung[] = [...levels, ""].map(level => ({ level, rules: [], count: { pass: 0, fail: 0, unrun: 0, review: 0 } }));
  for (const rule of Object.keys(score.rules || {}).sort()) {
    const outcome = outcomeOf(sc, score, rule, unjudged);
    if (!outcome) continue;
    const at = levels.indexOf(sc.rules?.[rule]?.level ?? "");
    const rung = rungs[at < 0 ? levels.length : at];
    rung.rules.push({ rule, title: ruleTitleOf(sc, rule), outcome, basis: basisOf(sc.rules?.[rule]) });
    rung.count[outcome]++;
  }
  return rungs.filter(r => r.level || r.rules.length);
}

/** A rung's outcome in a few words: "all 4 pass", or what stands out, failures first. */
export function rungWords(rung: Rung): string {
  const c = rung.count;
  if (!rung.rules.length) return "no checks";
  if (c.pass === rung.rules.length) return rung.rules.length === 1 ? "passes" : "all " + rung.rules.length + " pass";
  return [
    c.fail ? c.fail + (c.fail === 1 ? " fails" : " fail") : "",
    c.unrun ? c.unrun + " didn't run" : "",
    c.review ? c.review + " awaiting review" : "",
  ].filter(Boolean).join(" · ");
}

/** The outcome that colours a rung's words: a failure outweighs a check that didn't run, which outweighs one awaiting review. */
export function rungTone(rung: Rung): Outcome {
  return (["fail", "unrun", "review"] as const).find(o => rung.count[o] > 0) ?? "pass";
}

/**
 * Where an entity stands on one scorecard. `held`: the level holds. `top`: it holds the top level.
 * `unconfirmed`: the level rests on checks that didn't run (`unrun`) or on a review no agent has
 * done (`review`), so it is not held yet. `none`: it holds no level. `skipped`: out of scope.
 */
export interface CardStanding {
  name: string;
  state: "held" | "top" | "unconfirmed" | "none" | "skipped";
  /** The level the scorer reports, which an unconfirmed standing does not hold yet. */
  level: string;
  /** The level as this kind's page names it. */
  rung: string;
  reason?: "unrun" | "review";
  /** For `unrun`: how many checks at or below the level didn't run. */
  unrun: number;
  pass: number;
  checks: number;
}

export function cardStanding(D: ReportData, S: Summary, id: string, name: string): CardStanding {
  const sc = D.scorecards[name];
  const score = D.scores[name][id];
  const unjudged = unassessedIn(D, name, id);
  const outcomes = Object.keys(score.rules || {}).map(r => outcomeOf(sc, score, r, unjudged)).filter(Boolean);
  const base = { name, level: score.level, rung: ownLevel(D, S.kindOf[id], score.level, name), unrun: 0, pass: outcomes.filter(o => o === "pass").length, checks: outcomes.length };
  if (score.level === "skipped") return { ...base, state: "skipped" };
  const unrun = unrunIn(sc, score).length;
  if (unrun) return { ...base, state: "unconfirmed", reason: "unrun", unrun };
  if (score.level === "none") return { ...base, state: "none" };
  if (unjudged) return { ...base, state: "unconfirmed", reason: "review" };
  const levels = sc.levels || [];
  return { ...base, state: score.level === levels[levels.length - 1] ? "top" : "held" };
}

/**
 * The verdict in one or two sentences, before any table: the level held on each scorecard, then
 * any level not confirmed yet and why. With more than three scorecards it counts them instead of
 * naming each. `title` names a scorecard.
 */
export function standingSentence(standings: readonly CardStanding[], title: (name: string) => string): string {
  const open = standings.filter(s => s.state !== "skipped");
  if (!open.length) return "";
  const many = open.length > 3;
  const held = open.filter(s => s.state === "held" || s.state === "top");
  const out: string[] = [];
  // Held levels in the page's order (lowest first), grouped so equal levels share a clause.
  const byRung = new Map<string, CardStanding[]>();
  for (const s of held) byRung.set(s.rung, [...(byRung.get(s.rung) ?? []), s]);
  const clauses = [...byRung.entries()].map(([rung, list]) => {
    if (many) return cap(rung) + " on " + list.length;
    return cap(rung) + (list.every(s => s.state === "top") ? ", the top level," : "") + " on " + andList(list.map(s => title(s.name)));
  });
  if (clauses.length) out.push(andList(clauses) + (many ? " of " + open.length + " scorecards" : "") + ".");
  const none = open.filter(s => s.state === "none");
  if (none.length) out.push(many ? "No level yet on " + plural(none.length, "scorecard") + "." : "No level yet on " + andList(none.map(s => title(s.name))) + ".");
  for (const s of open.filter(s => s.state === "unconfirmed")) {
    if (many) continue;
    out.push(s.reason === "unrun"
      ? title(s.name) + " can't be confirmed yet: " + plural(s.unrun, "check") + " didn't run in this build." + (s.level !== "none" ? " If " + (s.unrun === 1 ? "it passes" : "they pass") + ", it's " + cap(s.rung) + " there." : "")
      : title(s.name) + " shows " + cap(s.rung) + ", unconfirmed until an agent reviews it.");
  }
  const unconfirmed = open.filter(s => s.state === "unconfirmed").length;
  if (many && unconfirmed) out.push(plural(unconfirmed, "scorecard") + " can't be confirmed yet.");
  return out.join(" ");
}

function cap(word: string): string {
  return word ? word.charAt(0).toUpperCase() + word.slice(1) : word;
}

/** A rule's fix text with its placeholder (`crate:<name>`) filled in for this entity. */
export function fixFor(text: string, id: string | undefined): string {
  const kind = String(id || "").split(":")[0];
  return id && kind ? String(text).split(kind + ":<name>").join(id) : text;
}
