import { kindRole, scorecardRole } from "@seikika/ui/standard-role";
import type { ReportData } from "../types";
/** The standard level names, in ladder order, plus skipped. */
export var KNOWN = ["none", "bronze", "silver", "gold", "skipped"];

// Custom level names (a one-level scorecard's "ten", say) borrow the colour of the
// standard level at the same height, counted from the top.
export var ALIAS = {};
export var LEVEL_NOTE = {};
export var LEVEL_DEF = {};
export var ONLY_LEVEL = new Set();
export function aliasLevels(D: ReportData) {
  Object.entries(D.scorecards || {}).forEach(function (e) {
    var sc = e[1];
    var levels = sc.levels || [];
    levels.forEach(function (l, i) {
      if (KNOWN.indexOf(l) < 0 && !ALIAS[l]) {
        ALIAS[l] = ["gold", "silver", "bronze"][Math.min(2, levels.length - 1 - i)];
        var said = (sc.description || "").split(/(?<=\.)\s+/).filter(function (s) {
          return s.toLowerCase().split(/[^a-z0-9-]+/).indexOf(String(l).toLowerCase()) >= 0;
        })[0];
        if (said) LEVEL_DEF[l] = said.replace(/`/g, "");
        LEVEL_NOTE[l] = "“" + l + "” is a level " + (sc.title || e[0]) + " names itself" + (levels.length === 1 ? ": its only level, so reaching it is the top." : ", ranked like " + ALIAS[l] + ".") + (said ? " " + LEVEL_DEF[l] : "");
        if (levels.length === 1) ONLY_LEVEL.add(l);
      }
    });
  });
}

// Across scorecards, levels are compared on the standard ladder; where one scorecard alone rates a
// kind, its own level names ("within-limit") are what a reader saw on that scorecard. A scorecard
// that skips every entity of the kind rates none of them, so it does not count.
// With both roles in the report, only the kind's own side counts, as in `countsFor`; a level read
// from one of the other side's scorecards (`card`) keeps its own name.
export function ownLevel(D: ReportData, kind, l, card?: string) {
  var roles = Object.values(D.scorecards || {}).map(function (c) { return scorecardRole(c) === "meta" ? "meta" : "standard"; });
  var both = roles.indexOf("meta") >= 0 && roles.indexOf("standard") >= 0;
  var side = kindRole(kind, D.kinds) === "meta" ? "meta" : "standard";
  if (both && card && D.scorecards?.[card] && (scorecardRole(D.scorecards[card]) === "meta" ? "meta" : "standard") !== side) return l;
  var cards = Object.keys(D.scorecards || {})
    .filter(function (n) {
      return D.scorecards[n].kind === kind && !(D.comparisons || {})[n]
        && (!both || (scorecardRole(D.scorecards[n]) === "meta" ? "meta" : "standard") === side)
        && Object.values((D.scores || {})[n] || {}).some(function (s) { return s.level !== "skipped"; });
    })
    .map(function (n) {
      return D.scorecards[n];
    });
  if (cards.length !== 1 || l === "none" || l === "unscored") return l;
  var own = (cards[0].levels || []).find(function (x) {
    return x === l || known(x) === l;
  });
  return own || l;
}

export function known(l) {
  return KNOWN.indexOf(l) >= 0 ? l : ALIAS[l] || null;
}

// Two textures only: hatched for "not assessed by an agent yet", dotted for "checks not run".
// Not scored is absence, so it is a plain pale fill.
export var UNSCORED = "color-mix(in srgb,var(--faint) 45%,var(--bg))";
export var UNRUN = "radial-gradient(circle,var(--faint) 1.3px,transparent 1.7px) 0 0/5px 5px";

export function fill(l) {
  if (l === "unscored") return UNSCORED;
  return "var(--" + (known(l) || "accent") + ")";
}

export function ink(l) {
  return known(l) ? "var(--" + known(l) + "-ink)" : "var(--accent)";
}
