import type { ReportData } from "../types";
import { known } from "./levels";
import { firstSentence } from "./words";

export var RULE_TITLE = new Map();
export var RULE_WORDS = { api: "API", ci: "CI", id: "ID", ids: "IDs", mcp: "MCP", sdlc: "SDLC", sha: "SHA", otel: "OTel", otlp: "OTLP", cel: "CEL", url: "URL", ui: "UI", kubernetes: "Kubernetes" };
export var RULE_WHY = new Map();
export var SC_NAME = new WeakMap();
export function ruleTitles(D: ReportData) {
  RULE_TITLE.clear();
  RULE_WHY.clear();
  Object.entries(D.scorecards || {}).forEach(function (e) {
    if (e[1] && typeof e[1] === "object") SC_NAME.set(e[1], e[0]);
    Object.entries(e[1].rules || {}).forEach(function (r) {
      if (r[1] && r[1].title) RULE_TITLE.set(e[0] + "\u0000" + r[0], r[1].title);
      if (r[1] && r[1].rationale)
        RULE_WHY.set(
          e[0] + "\u0000" + r[0],
          firstSentence(r[1].rationale)
            .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
            .replace(/`/g, ""),
        );
    });
  });
}
// A rule's id (public-api-documented) in the reader's words (Public API documented), unless it names a title.
export function ruleTitle(scName, rule) {
  var t = RULE_TITLE.get(scName + "\u0000" + rule);
  if (t) return t;
  return String(rule)
    .split("-")
    .map(function (w, i) {
      if (Object.prototype.hasOwnProperty.call(RULE_WORDS, w)) return RULE_WORDS[w];
      return i ? w : w.charAt(0).toUpperCase() + w.slice(1);
    })
    .join(" ");
}

// The same, from the scorecard's definition rather than its name.
export function ruleTitleOf(sc, rule) {
  return ruleTitle(SC_NAME.get(sc) || "", rule);
}

export function isComparative(D: ReportData, name) {
  return !!(D.comparisons || {})[name];
}

export var LADDER = ["none", "bronze", "silver", "gold"];

export function rankLevel(l) {
  if (l == null) return 9;
  var k = known(l);
  return k ? LADDER.indexOf(k) : 0;
}

export function floorOf(D: ReportData, name) {
  var sc = (D.scorecards || {})[name];
  if (!sc) return null;
  var order = ["none"].concat(sc.levels || []);
  var best = null as { level: string; rank: number } | null;
  Object.keys((D.scores || {})[name] || {}).forEach(function (id) {
    if (id.indexOf("/demo/") >= 0) return;
    var row = D.scores[name][id];
    if (!row || row.level === "skipped") return;
    var rules = row.rules || {};
    var keys = Object.keys(rules);
    if (
      keys.length &&
      keys.every(function (k) {
        return rules[k] === "unknown";
      })
    )
      return;
    var r = order.indexOf(row.level);
    if (best == null || r < best.rank) best = { level: row.level, rank: r };
  });
  return best ? best.level : null;
}
