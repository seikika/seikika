import type { ReportData } from "../types";
import type { Row } from "./summary";
import { levelOrder } from "./bars";
import { isTop, shortId, title } from "./rings";
import { LADDER, floorOf, isComparative, rankLevel, ruleTitle } from "./rules";
import { blockers } from "./status";
import { unassessedIn } from "./tracks";
import { plural } from "./words";

// The first scorecard on a track that can still rise, with the rule most of its lowest entities need.
// A scorecard's own level name ("ten", "clean") is quoted so it reads as a name, not a stray word.
// "Ten" is an OpenSSF check id. In a next-step sentence it reads as a stray word, and as a link it is under 24 px wide.
export function ruleWords(name, rule) {
  var t = ruleTitle(name, rule);
  return t === "Ten" ? "a score of 10" : t;
}

export function levelName(l) {
  return l === "none" || l === "not scored" || LADDER.indexOf(l) >= 0 ? l : "“" + l + "”";
}

// The weakest scorecard on a track, when it sits more than one level below its top.
// Lifting it does not move the track's percentage, so the list says so beside the row the Next box names.
export function idleLowestMark(D: ReportData, name) {
  var sc = (D.scorecards || {})[name];
  if (!sc || !sc.track || isComparative(D, name)) return null;
  var peers = Object.keys(D.scorecards || {}).filter(function (n) {
    return ((D.scorecards || {})[n] || {}).track === sc.track && !isComparative(D, n);
  });
  var ranked = peers
    .map(function (n) {
      return { n: n, floor: floorOf(D, n) };
    })
    .filter(function (x) {
      return x.floor && !isTop(D, x.n, x.floor);
    });
  ranked.sort(function (a, b) {
    return rankLevel(a.floor) - rankLevel(b.floor) || title(D, a.n).localeCompare(title(D, b.n));
  });
  if (!ranked.length || ranked[0].n !== name) return null;
  var order = ["none"].concat((sc.levels || []).filter(function (l) { return l !== "none"; }));
  var idx = order.indexOf(ranked[0].floor as string);
  if (idx < 0 || idx >= order.length - 2) return null;
  return "Lowest on this track; lifting it adds no points until those entities reach the top level.";
}

export function nextMedal(D: ReportData, cards) {
  for (var i = 0; i < cards.length; i++) {
    var c = cards[i];
    var sc = (D.scorecards || {})[c.row.name] || {};
    var up = c.floor && nextLevel(sc, c.floor);
    if (!up) continue;
    var held: Record<string, number> = {};
    var low = 0;
    Object.values((D.scores || {})[c.row.name] || {}).forEach(function (s) {
      if (s.level !== c.floor) return;
      low++;
      blockers(sc, s, up).forEach(function (n) {
        held[n] = (held[n] || 0) + 1;
      });
    });
    var best = Object.entries(held).sort(function (a, b) {
      return b[1] - a[1] || a[0].localeCompare(b[0]);
    })[0];
    return { name: c.row.name, floor: c.floor, up: up, low: low, rule: best && best[0], n: best ? best[1] : 0 };
  }
  return null;
}

// A decision file's basename is an id. The next step leads with what it is; the filename follows in small type.
export function entityLead(id) {
  var file = shortId(id);
  if (/^D0[0-9A-Z]{8,}\.md$/.test(file)) return { label: "Decision record", file: file };
  return { label: file, file: null };
}

// The entities sitting at `level` on a scorecard, when a reader can hold the list (three or fewer).
export function namedAtIds(D: ReportData, name, level): string[] | null {
  var ids = Object.keys((D.scores || {})[name] || {})
    .filter(function (id) {
      return D.scores[name][id].level === level;
    })
    .sort();
  return ids.length && ids.length <= 3 ? ids : null;
}

export type Mover = { r: Row; n: number; below: string; top: string; gain: number; rule: [string, number] | undefined; waits: [string, number] | false | undefined };

// Steps that raise a track's ring, largest first: lifting a scorecard's entities one level below its
// top to the top, since the ring averages each scorecard's share at its top level.
export function ringMovers(D: ReportData, cards): Mover[] {
  var rows: Row[] = cards
    .map(function (c) {
      return c.row;
    })
    .filter(function (r) {
      return !r.compare && r.scored;
    });
  var out: Mover[] = [];
  rows.forEach(function (r) {
    var lv = (r.sc.levels || []).filter(function (l) {
      return l !== "none";
    });
    if (lv.length < 1 || r.topShare >= 100) return;
    var below = lv.length > 1 ? lv[lv.length - 2] : "none";
    var p = (r.parts || []).find(function (x) {
      return x.level === below;
    });
    var n = p ? p.n : 0;
    var gain = n ? (n / r.scored) * 100 / rows.length : 0;
    if (gain < 1) return;
    var top = lv[lv.length - 1];
    var sc = (D.scorecards || {})[r.name] || {};
    var held: Record<string, number> = {};
    var unrun: Record<string, number> = {};
    var order = sc.levels || [];
    Object.values((D.scores || {})[r.name] || {}).forEach(function (s) {
      if (s.level !== below) return;
      blockers(sc, s, top).forEach(function (k) {
        held[k] = (held[k] || 0) + 1;
      });
      Object.keys(s.rules || {}).forEach(function (k) {
        if (s.rules[k] === "unknown" && order.indexOf(((sc.rules || {})[k] || {}).level) <= order.indexOf(top)) unrun[k] = (unrun[k] || 0) + 1;
      });
    });
    var byCount = function (x, y) {
      return y[1] - x[1] || x[0].localeCompare(y[0]);
    };
    var waits = Object.entries(unrun).sort(byCount)[0];
    var rule = Object.entries(held).sort(byCount)[0] as [string, number] | undefined;
    out.push({ r: r, n: n, below: below, top: top, gain: gain, rule: rule, waits: waits });
  });
  return out.sort(function (a, b) {
    return b.gain - a.gain || a.r.name.localeCompare(b.r.name);
  });
}

export function points(g: number) {
  var p = Math.round(g);
  return p + (p === 1 ? " point" : " points");
}

// The verified step that moves a track's percentage most. The same step leads the overview and the track card.
export function verifiedMover(D: ReportData, cards): Mover | null {
  if (!Object.keys(D.tracks || {}).length) return null;
  return (
    ringMovers(D, cards).find(function (m) {
      return !m.waits;
    }) || null
  );
}

export function ownerName(o) {
  return String(o || "").replace(/^(group|user):/, "");
}

// Campaigns measure progress to a target, so they get a bar with a target tick; rings are kept for
// a track's share at the top level.
export function goalWords(each) {
  return (
    each.filter(function (p) {
      return p.met;
    }).length +
    " of " +
    plural(each.length, "scorecard") +
    " at target"
  );
}

export function nextLevel(sc, level) {
  var order = sc.levels || [];
  if (level === "none") return order[0] || null;
  var i = order.indexOf(level);
  return i >= 0 && i < order.length - 1 ? order[i + 1] : null;
}

export function campaignState(c) {
  if (!c.inScope && c.measure == null) return "empty";
  return c.onTarget ? "on" : "off";
}

// A campaign whose scorecards rate different kinds has no shared scope, so each included scorecard is
// measured against the campaign's target on its own.
export function includeProgress(D: ReportData, c) {
  var target = c.targetPercent == null ? 100 : c.targetPercent;
  return (c.includes || []).map(function (i) {
    var sc = (D.scorecards || {})[i.scorecard];
    var order = levelOrder(sc && sc.levels);
    var goal = i.atLeast ? order.indexOf(i.atLeast) : order.length - 2;
    var ratedIds = Object.keys((D.scores || {})[i.scorecard] || {}).filter(function (id) {
      return D.scores[i.scorecard][id].level !== "skipped";
    });
    var rated = ratedIds.map(function (id) {
      return D.scores[i.scorecard][id];
    });
    var below = rated.filter(function (x) {
      return order.indexOf(x.level) < goal;
    }).length;
    var hollow = ratedIds.filter(function (id) {
      return order.indexOf(D.scores[i.scorecard][id].level) >= goal && unassessedIn(D, i.scorecard, id);
    }).length;
    var pct = rated.length ? Math.floor((100 * (rated.length - below)) / rated.length) : 0;
    return { name: i.scorecard, title: title(D, i.scorecard), known: !!sc, goal: order[goal], rated: rated.length, below: below, hollow: hollow, pct: pct, met: rated.length > 0 && pct >= target };
  });
}

// "on", "off" or "empty" for every campaign, judging one scored per scorecard by its scorecards.
export function campaignStanding(D: ReportData, c) {
  var state = campaignState(c);
  if (state !== "empty") return state;
  var each = includeProgress(D, c).filter(function (p) {
    return p.known;
  });
  if (each.some(p => p.rated && !p.met)) return "off";
  return each.length && each.every(p => p.met) ? "on" : "empty";
}
