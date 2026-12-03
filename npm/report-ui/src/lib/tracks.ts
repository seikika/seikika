import type { Summary } from "./summary";
import type { ReportData } from "../types";

export type Tally = { ahead: number; parity: number; behind: number; unknown: number };
import { capsRepo, title } from "./rings";
import { LADDER, floorOf, isComparative, rankLevel } from "./rules";

export function trackTitle(D: ReportData, name) {
  var t = (D.tracks || {})[name];
  return (t && t.title) || name;
}

// A track's standing: for level scorecards, the share of entities at the top level averaged
// over its scorecards; for comparisons, the factors at parity or ahead.
export function trackStats(D: ReportData, S: Summary, name) {
  var rows = S.rows.filter(function (r) {
    return (r.sc.track || null) === (name || null);
  });
  var compare =
    rows.length > 0 &&
    rows.every(function (r) {
      return isComparative(D, r.name);
    });
  var noneIds: Record<string, boolean> = {};
  var noneRows = 0;
  var shares: number[] = [];
  var scoredRows = 0;
  var capped: string[] = [];
  var short: string[] = [];
  // Every scored scorecard counts at its own top level, in every portal; one whose ladder stops
  // below gold is named, and one that also caps the repository level gets a lock note.
  var cards = rows.map(function (r) {
    if (!r.compare) {
      var scoredHere = (D.scores || {})[r.name] || {};
      Object.keys(scoredHere).forEach(function (id) {
        if (scoredHere[id].level === "none") noneIds[id] = true;
      });
      // The scorecard cards list a row each. Their sum is larger when one entity is at none on more than one.
      noneRows += r.none || 0;
      if (r.scored) {
        scoredRows++;
        shares.push(r.topShare);
        if (capsRepo(D, r.name, floorOf(D, r.name))) capped.push(r.name);
        var lv = ((D.scorecards || {})[r.name] || {}).levels || [];
        var top = lv[lv.length - 1];
        if (top && LADDER.indexOf(top) > 0 && top !== LADDER[LADDER.length - 1]) short.push(r.name);
      }
    }
    return { row: r, floor: r.compare ? null : floorOf(D, r.name) };
  });
  cards.sort(function (a, b) {
    return rankLevel(a.floor) - rankLevel(b.floor) || (a.row.topShare || 0) - (b.row.topShare || 0) || b.row.none - a.row.none || title(D, a.row.name).localeCompare(title(D, b.row.name));
  });
  var verdicts: Tally & { rules?: { ahead: number; parity: number; behind: number; total: number }; both?: Both; majority?: boolean } = { ahead: 0, parity: 0, behind: 0, unknown: 0 };
  var behind: string[] = [];
  rows.forEach(function (r) {
    if (!r.compare) return;
    var c = (D.comparisons || {})[r.name];
    var v = (c.verdict || {})[(c.peers || [])[0]] || "unknown";
    verdicts[v] = (verdicts[v] || 0) + 1;
    if (v === "behind") behind.push(title(D, r.name));
    var rules = verdicts.rules || (verdicts.rules = { ahead: 0, parity: 0, behind: 0, total: 0 });
    var k = { ahead: 0, parity: 0, behind: 0, unknown: 0 };
    Object.keys(c.rules || {}).forEach(function (rule) {
      var x = (c.rules[rule] || {})[(c.peers || [])[0]];
      if (x in rules) rules[x]++;
      rules.total++;
      k[x in k ? x : "unknown"]++;
    });
    var both = verdicts.both || (verdicts.both = { strict: { ahead: 0, parity: 0, behind: 0, unknown: 0 }, majority: { ahead: 0, parity: 0, behind: 0, unknown: 0 } });
    both.strict[standingBy(k, false)]++;
    both.majority[standingBy(k, true)]++;
  });
  var pct = compare
    ? Math.round(((verdicts.ahead + verdicts.parity) / rows.length) * 100)
    : shares.length
      ? Math.round(
          shares.reduce(function (a, b) {
            return a + b;
          }, 0) / shares.length,
        )
      : null;
  var campaigns = Object.keys(D.campaigns || {}).filter(function (n) {
    return (D.campaigns || {})[n].track === name;
  });
  var majority = compare && byMajority(D, rows.map(function (r) {
    return r.name;
  }));
  if (compare) verdicts.majority = majority;
  return { name: name, def: (D.tracks || {})[name] || {}, rows: rows, cards: cards, compare: compare, majority: majority, none: Object.keys(noneIds).length, noneRows: noneRows, pct: pct, averaged: shares.length, scoredRows: scoredRows, capped: capped, short: short, verdicts: verdicts, behind: behind, campaigns: campaigns };
}

export function tracksSorted(D: ReportData, S: Summary) {
  return Object.keys(D.tracks || {})
    .map(function (n) {
      return trackStats(D, S, n);
    })
    .sort(function (a, b) {
      return (a.compare ? 1 : 0) - (b.compare ? 1 : 0) || (a.pct == null ? 101 : a.pct) - (b.pct == null ? 101 : b.pct) || b.none - a.none || a.name.localeCompare(b.name);
    });
}

export function unassessedIn(D: ReportData, card, id) {
  return ((D.unassessed || {})[card] || []).indexOf(id) >= 0;
}

export function furthestTrack(D: ReportData, S: Summary) {
  var t = tracksSorted(D, S).find(function (t) {
    return !t.compare && t.pct != null && t.pct < 100;
  });
  return t ? t.name : null;
}

// One hue for a share at the top level, so arc length alone carries it. Grey stays "not scored" and
// parity, red the none level and "behind", and bronze, silver and gold belong to medals.
export var RAMP = "var(--pass)";

export function trackColor(t) {
  if (t.compare) return "var(--accent)";
  if (t.pct == null) return "var(--faint)";
  return RAMP;
}

export var STANDING_MARK = { ahead: "▲", parity: "=", behind: "▼", unknown: "?" };

// Whether every named comparison tallies its factors by the majority of rules rather than behind-on-any
// (D01M87WF2QZVPTD8CGDZKY133CD).
export function byMajority(D: ReportData, names) {
  return (
    names.length > 0 &&
    names.every(function (n) {
      return ((D.comparisons || {})[n] || {}).verdictRule === "majority";
    })
  );
}

export type Both = { strict: Tally; majority: Tally };

// A factor's standing from its rules' standings under either counting rule (D01M87WF2QZVPTD8CGDZKY133CD):
// strict is behind if any rule is behind, majority follows whichever side has more rules.
export function standingBy(k: Tally, majority: boolean): keyof Tally {
  if (majority) return k.unknown ? "unknown" : k.ahead > k.behind ? "ahead" : k.behind > k.ahead ? "behind" : "parity";
  return k.behind ? "behind" : k.unknown ? "unknown" : k.ahead ? "ahead" : "parity";
}

// The chip for a factor whose rules split both ways, or that leads on under half of them.
export function factorChip(v, counts, total) {
  if (counts.ahead && counts.behind) return v + ", mixed";
  return v === "ahead" && counts.ahead * 2 < total ? "narrowly ahead" : null;
}

// "Seikika is behind Backstage", in words that read as a sentence.
export function standingPhrase(a, s, b) {
  if (s === "ahead") return a + " ahead of " + b;
  if (s === "behind") return a + " behind " + b;
  if (s === "parity") return a + " at parity with " + b;
  return a + " vs " + b + ": not measured";
}

export function standingColor(s) {
  return s === "ahead" ? "var(--pass)" : s === "behind" ? "var(--fail)" : s === "parity" ? "var(--muted)" : "var(--unknown)";
}
