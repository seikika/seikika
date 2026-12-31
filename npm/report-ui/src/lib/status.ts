import type { ReportData } from "../types";
import { levelName } from "./campaigns";
import { title } from "./rings";
import { floorOf } from "./rules";
import { andList, fmt } from "./words";

export function daysLeft(end) {
  if (!end) return null;
  var ms = Date.parse(end + "T23:59:59Z") - Date.now();
  return isNaN(ms) ? null : Math.ceil(ms / 86400000);
}

export function isPassing(o) {
  return o === "pass" || o === "waived";
}

// A check that was not run ("unknown") is not a failure: the scorer lets it hold a level provisionally.
export function isFailing(o) {
  return o != null && !isPassing(o) && o !== "skipped" && o !== "unknown";
}

// A scored entity whose level is kept but whose rule outcomes are withheld from this reader (details
// redacted upstream: the level survives but `rules` is dropped). Its outcomes are unknown to the
// reader, so counts must treat it as hidden, not as a silent pass or "0 of 0". `skipped` entities are
// out of scope, not hidden.
export function isHidden(score) {
  return score != null && score.level !== "skipped" && !score.rules;
}

// The rules an entity still fails at or below `level` (what stands between it and that level).
export function blockers(sc, score, level) {
  var order = sc.levels || [];
  var cap = order.indexOf(level);
  return Object.keys(score.rules || {})
    .filter(function (n) {
      var rl = ((sc.rules || {})[n] || {}).level;
      return isFailing(score.rules[n]) && order.indexOf(rl) <= cap;
    })
    .sort();
}

// One bar per scorecard on a track, filled to its share at the top level; the dashed line is their
// average, which is the track's ring.
export function ringWords(t) {
  return "average share at the top level, across its " + fmt(t.averaged) + " scorecards";
}

// A scorecard whose ladder stops below gold: its share is at its own top level, which a reader would
// otherwise take for gold.
export function shortWhy(D: ReportData, t) {
  if (!(t.short || []).length) return "";
  return andList(
    t.short.map(function (n) {
      var lv = ((D.scorecards || {})[n] || {}).levels || [];
      return title(D, n) + " (top level " + lv[lv.length - 1] + ")";
    }),
  ) + (t.short.length === 1 ? " stops below gold, so the ring counts its share at that top level" : " stop below gold, so the ring counts each one's share at its own top level");
}

export function ringWhy(D: ReportData, t) {
  if (!t.capped.length) return "";
  var lv = levelName(floorOf(D, t.capped[0]));
  return (
    andList(
      t.capped.map(function (n) {
        return title(D, n);
      }),
    ) +
    (t.capped.length === 1 ? " holds the repository level at " + lv + " until it gains a higher level" : " hold the repository level until they gain a higher level")
  );
}
