import type { Summary } from "./summary";
import type { ReportData } from "../types";
import { levelName } from "./campaigns";
import { ruleTitleOf } from "./rules";
import { andList, plural } from "./words";

export function levelOrder(levels) {
  return ["none"].concat(levels || [], ["skipped"]);
}

// One segment of a level bar: entities at a level, split out when the level may not hold.
export interface Part {
  level: string;
  n: number;
  unrun?: boolean;
  hollow?: boolean;
}

export function tallyLevels(rows: [string, { level: string }][], order: string[]): Part[] {
  var tally = {};
  rows.forEach(function (pair) {
    tally[pair[1].level] = (tally[pair[1].level] || 0) + 1;
  });
  return order
    .filter(function (l) {
      return tally[l];
    })
    .map(function (l) {
      return { level: l, n: tally[l] };
    });
}

export function splitUnassessed(D: ReportData, name, parts: Part[]) {
  var ids = (D.unassessed || {})[name] || [];
  var sc = (D.scorecards || {})[name];
  var rows = (D.scores || {})[name] || {};
  var unassessed = new Set(ids);
  var by = new Map();
  var unrunBy = new Map();
  Object.keys(rows).forEach(function (id) {
    var s = rows[id];
    if (!s || s.level === "skipped") return;
    if (unassessed.has(id)) by.set(s.level, (by.get(s.level) || 0) + 1);
    else if (unrunIn(sc, s).length) unrunBy.set(s.level, (unrunBy.get(s.level) || 0) + 1);
  });
  var out: Part[] = [];
  parts.forEach(function (p) {
    var u = Math.min(by.get(p.level) || 0, p.n);
    var r = Math.min(unrunBy.get(p.level) || 0, p.n - u);
    if (p.n - u - r) out.push({ level: p.level, n: p.n - u - r });
    if (r) out.push({ level: p.level, n: r, unrun: true });
    if (u) out.push({ level: p.level, n: u, hollow: true });
  });
  return out;
}

// A kind's entities by their weakest level, with the levels that may not hold split out as in a scorecard bar.
export function kindParts(S: Summary, ids) {
  var tally = new Map();
  ids.forEach(function (id) {
    var key = (S.worst[id] || "unscored") + "|" + (S.worst[id] ? S.worstState.get(id) || "" : "");
    tally.set(key, (tally.get(key) || 0) + 1);
  });
  var out: Part[] = [];
  ["none", "bronze", "silver", "gold", "unscored"].forEach(function (l) {
    ["", "unrun", "hollow"].forEach(function (st) {
      var n = tally.get(l + "|" + st);
      if (n) out.push({ level: l, n: n, unrun: st === "unrun", hollow: st === "hollow" });
    });
  });
  return out;
}

export function unassessedOf(D: ReportData, name) {
  var rows = (D.scores || {})[name] || {};
  return ((D.unassessed || {})[name] || []).filter(function (id) {
    return rows[id] && rows[id].level !== "skipped";
  }).length;
}

// An agent-judged level with no assessment behind it is drawn dashed, the same everywhere it is shown.
// Checks at or below an entity's level that were not run in this build: the level holds only if they pass.
export function unrunIn(sc, score) {
  var order = (sc && sc.levels) || [];
  var here = order.indexOf(score.level);
  return Object.keys(score.rules || {}).filter(function (r) {
    return score.rules[r] === "unknown" && order.indexOf(((sc.rules || {})[r] || {}).level) <= here;
  });
}

// How many in-scope entities of a scorecard hold a level that rests on checks not run in this build.
export function provisionalOf(D: ReportData, name) {
  var sc = (D.scorecards || {})[name];
  var rows = (D.scores || {})[name] || {};
  return Object.keys(rows).filter(function (id) {
    return rows[id].level !== "skipped" && unrunIn(sc, rows[id]).length > 0;
  }).length;
}

// A level that may not hold is dashed everywhere it is drawn, with the reason beside it. `quiet`
// keeps the outline but drops the tag, for a column whose header already says it once.
// "2 checks were not run in this build: A and B, both needed for bronze."
export function unrunWords(sc, names) {
  var lv = names.map(function (n) {
    return ((sc.rules || {})[n] || {}).level;
  });
  var same = lv.every(function (l) {
    return l === lv[0];
  });
  var list = same
    ? andList(names.map(function (n) {
        return ruleTitleOf(sc, n);
      })) + (lv[0] ? (names.length === 1 ? ", needed for " : names.length === 2 ? ", both needed for " : ", all needed for ") + levelName(lv[0]) : "")
    : andList(names.map(function (n, i) {
        return ruleTitleOf(sc, n) + (lv[i] ? " (" + levelName(lv[i]) + ")" : "");
      }));
  return plural(names.length, "check") + " " + (names.length === 1 ? "was" : "were") + " not run in this build: " + list + ".";
}
