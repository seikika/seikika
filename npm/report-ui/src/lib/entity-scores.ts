import type { ReportData, Score } from "../types";
import { unrunIn, unrunWords } from "./bars";
import { basisOf } from "./basis";
import { levelName, nextLevel } from "./campaigns";
import { ownLevel } from "./levels";
import { isComparative, ruleTitleOf } from "./rules";
import { blockers, isPassing } from "./status";
import type { Summary } from "./summary";
import { unassessedIn } from "./tracks";
import { plural } from "./words";

/** A rule's evidence on one entity, as a list. */
export function evidenceItems(score: Score, name: string): unknown[] {
  const ev = (score.evidence || {})[name];
  return ev == null ? [] : Array.isArray(ev) ? ev : [ev];
}

/** A judged rule whose only evidence is that no assessment exists has not failed a review. */
export function noReviewYet(rule: { basis?: string } | null | undefined, items: readonly unknown[]): boolean {
  if (basisOf(rule) !== "judged" || !items.length) return false;
  return items.every(s => {
    const t = String(s).trim().toLowerCase();
    return t.indexOf("not assessed") === 0 || t.indexOf("not reviewed") === 0 || t.indexOf("no current assessment") === 0 || t.indexOf("no current review") === 0;
  });
}

/** Whether a scorecard has scored nothing at all. Its source may never have delivered, so no item is outside it either. */
export function scoredNothing(D: ReportData, name: string): boolean {
  return Object.values(D.scores?.[name] ?? {}).every(score => score.level === "skipped");
}

/** The words for an outcome: a check that did not run, or a judged rule with no assessment, is not a failure. */
export function outcomeText(o: string, absent: boolean): string {
  if (o === "unknown" || (o === "fail" && absent)) return o === "unknown" ? "didn't run" : "awaiting review";
  return o === "fail" ? "fails" : o;
}

const METALS = ["none", "bronze", "silver", "gold"];

/** One scorecard's line in an entity's level: its own status, so a medal never blends scorecards. */
export type CardLine =
  | { name: string; unrun: true; words: string; failSentence: string }
  | { name: string; unrun: false; hollow: boolean; rung: string; hold: string; level: string };

/**
 * What an entity's page says about its scores: the scorecards that rate it, lowest level first, the
 * level it shows and why, and its checks by outcome and basis.
 */
export function entityScores(D: ReportData, S: Summary, id: string) {
  const kind: string | undefined = S.kindOf[id];
  const metalOf = (name: string) => {
    const lv = D.scores[name][id].level;
    if (METALS.indexOf(lv) >= 0) return lv;
    const levels = D.scorecards[name]?.levels || [];
    const index = levels.indexOf(lv);
    return index < 0 ? "none" : ["gold", "silver", "bronze"][Math.min(2, levels.length - 1 - index)];
  };
  // Lowest level first, so the scorecard that holds the entity's level is the first one on the page.
  const placeOf = (name: string) => {
    if (isComparative(D, name)) return 9;
    if (D.scores[name][id].level === "skipped") return 8;
    return METALS.indexOf(metalOf(name));
  };
  const cards = Object.keys(D.scorecards || {})
    .filter(name => D.scores[name] && D.scores[name][id])
    .map((n, i) => ({ n, i }))
    .sort((a, b) => placeOf(a.n) - placeOf(b.n) || a.i - b.i)
    .map(x => x.n);
  const total = { pass: 0, fail: 0, unrun: 0, unassessed: 0, all: 0 };
  const bases = { measured: 0, judged: 0 };
  for (const n of cards) {
    if (isComparative(D, n)) continue;
    const rules = D.scores[n][id].rules || {};
    const unread = unassessedIn(D, n, id);
    for (const r of Object.keys(rules)) {
      const o = rules[r];
      if (o === "skipped") continue;
      total.all++;
      const rule = (D.scorecards[n].rules || {})[r];
      bases[basisOf(rule)]++;
      const absent = (basisOf(rule) === "judged" && isPassing(o) && unread) || noReviewYet(rule, evidenceItems(D.scores[n][id], r));
      if (absent) total.unassessed++;
      else if (o === "unknown") total.unrun++;
      else if (o === "fail") total.fail++;
      else if (isPassing(o)) total.pass++;
    }
  }
  // Each scorecard stands on its own. One unrun check does not wipe a level another scorecard has established.
  const openCards = cards.filter(n => !isComparative(D, n) && D.scores[n][id].level !== "skipped");
  const unsetCards = openCards.filter(n => unrunIn(D.scorecards[n], D.scores[n][id]).length > 0);
  const setCards = openCards.filter(n => unsetCards.indexOf(n) < 0);
  const whollyUnset = setCards.length === 0 && unsetCards.length > 0;
  const worstSet = setCards.slice().sort((a, b) => placeOf(a) - placeOf(b))[0];
  const shown: string | null = whollyUnset ? null : worstSet ? D.scores[worstSet][id].level : S.worst[id];
  const shownHollow = !!(worstSet && unassessedIn(D, worstSet, id));
  const atTop = setCards.length > 0 && unsetCards.length === 0 && setCards.every(n => {
    const lv = (D.scorecards[n] || {}).levels || [];
    return D.scores[n][id].level === lv[lv.length - 1];
  });
  // One line per scorecard, so a medal never blends an established level with a scorecard that has no level.
  const mixed = unsetCards.length > 0 && setCards.length > 0;
  const lines: CardLine[] = openCards.map(n => {
    const sc = D.scorecards[n];
    const score = D.scores[n][id];
    const unrun = unrunIn(sc, score);
    // Each scorecard names its own status. One headline would blend a failure with checks that never ran.
    if (unrun.length) {
      const failed = Object.keys(score.rules || {}).filter(k => score.rules[k] === "fail");
      let failSentence = "";
      if (failed.length) {
        const levels: string[] = [];
        for (const k of failed) {
          const lv = ((sc.rules || {})[k] || {}).level;
          if (lv && levels.indexOf(lv) < 0) levels.push(lv);
        }
        const names = failed.map(k => ruleTitleOf(sc, k));
        const named = names.length === 1 ? names[0] : names.slice(0, -1).join(", ") + " and " + names[names.length - 1];
        failSentence = named + (failed.length === 1 ? " fails" : " fail") + " on evidence. " + (levels.length === 1 ? "That blocks " + levelName(levels[0]) : "They block " + levels.join(" and ")) + ", not the medal.";
      }
      return { name: n, unrun: true as const, words: unrunWords(sc, unrun), failSentence };
    }
    const next = nextLevel(sc, score.level);
    const need = next ? blockers(sc, score, next) : [];
    const holdRule = need.length === 1 ? (sc.rules || {})[need[0]] || {} : null;
    const hold =
      need.length === 1
        ? ". Held by " + ruleTitleOf(sc, need[0]) + (score.rules[need[0]] === "unknown" ? ", which was not run" : noReviewYet(holdRule, evidenceItems(score, need[0])) ? ", which has no assessment yet" : ", which fails")
        : need.length
          ? ". " + plural(need.length, "rule") + " short of " + levelName(next)
          : "";
    return { name: n, unrun: false as const, hollow: unassessedIn(D, n, id), rung: ownLevel(D, kind, score.level, n), hold, level: score.level };
  });
  return { kind, cards, total, bases, openCards, setCards, unsetCards, whollyUnset, shown, shownHollow, atTop, mixed, lines };
}
