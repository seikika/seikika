import type { ReportData } from "../types";
import { repoLevel } from "./summary";

function factorWord(n) {
  return n === 1 ? "factor" : "factors";
}

// The strict count is worded as factors, not as another "ahead on N", so it cannot be read as the verdict digits.
export function countWords(c, key?: "strict" | "majority") {
  if (key === "strict") {
    var has = function (n) {
      return n === 1 ? "has" : "have";
    };
    var is = function (n) {
      return n === 1 ? "is" : "are";
    };
    return [
      c.ahead + " " + factorWord(c.ahead) + " " + has(c.ahead) + " no rule behind",
      c.parity ? c.parity + " " + factorWord(c.parity) + " " + is(c.parity) + " at parity" : null,
      c.behind + " " + factorWord(c.behind) + " " + has(c.behind) + " at least one rule behind",
      c.unknown ? c.unknown + " " + factorWord(c.unknown) + " " + is(c.unknown) + " not measured" : null,
    ]
      .filter(Boolean)
      .join(". ");
  }
  return ["ahead on " + c.ahead, c.parity ? "at parity on " + c.parity : null, "behind on " + c.behind, c.unknown ? "not measured on " + c.unknown : null].filter(Boolean).join(", ");
}

function sameCount(a, b) {
  return a.ahead === b.ahead && a.parity === b.parity && a.behind === b.behind && a.unknown === b.unknown;
}

// Both counting rules, always strict first and majority second, so two portals that declare
// different rules still show the same two numbers in the same place (D01M87WF2QZVPTD8CGDZKY133CD).
export var COUNTS = [
  { key: "strict", label: "Strict count", def: "a factor is behind if any one of its rules is behind" },
  { key: "majority", label: "Majority count", def: "a factor follows whichever side more of its rules are on" },
] as const;

export function tallyWords(v, n) {
  if (n && v.unknown >= n) return "not measured yet: no factor has values for both products";
  var b = v.both;
  if (!b || v.majority == null) return countWords(v) + " of " + n + " factors";
  var mineKey: "strict" | "majority" = v.majority ? "majority" : "strict";
  var otherKey: "strict" | "majority" = v.majority ? "strict" : "majority";
  var clause = function (key: "strict" | "majority") {
    return key === "strict" ? countWords(b[key], key) : countWords(b[key], key) + " of " + n + " factors";
  };
  if (sameCount(b.strict, b.majority)) return clause(mineKey) + ", by the " + mineKey + " count, this comparison's verdict. The " + otherKey + " count agrees.";
  if (mineKey === "strict") return clause("strict") + ". The strict count is this comparison's verdict. By the majority count, " + clause("majority") + ".";
  return clause("majority") + " by the majority count, this comparison's verdict. By the strict count, " + clause("strict") + ".";
}

// The factor count in a few words, for strips and cards.
export function tallyShort(v, n) {
  if (n && v.unknown >= n) return "not measured yet";
  var b = v.both;
  if (!b || v.majority == null) return "ahead on " + v.ahead + " of " + n + " factors";
  if (sameCount(b.strict, b.majority)) return "ahead on " + v.ahead + " of " + n + " factors, by the " + (v.majority ? "majority" : "strict") + " count";
  var mine = v.majority ? b.majority : b.strict;
  return "ahead on " + mine.ahead + " of " + n + " factors, behind on " + mine.behind + " (" + (v.majority ? "majority" : "strict") + " count, the verdict)";
}

var UNIQUE = new Map<string, string>();

function baseName(s: string) {
  var i = Math.max(s.lastIndexOf("/"), s.lastIndexOf(":"));
  return i >= 0 && i < s.length - 1 ? s.slice(i + 1) : s;
}

// Entities whose basenames collide (three check.go files) are named by the shortest path suffix
// that tells them apart, wherever shortId names them.
export function registerIds(ids: string[]) {
  UNIQUE = new Map();
  var byBase = new Map<string, string[]>();
  // The same file can be an entity of several kinds; only names within one kind need to differ.
  ids.forEach(function (id) {
    var b = id.slice(0, Math.max(id.indexOf(":"), 0)) + "|" + baseName(id);
    (byBase.get(b) || byBase.set(b, []).get(b)!).push(id);
  });
  byBase.forEach(function (group) {
    if (group.length < 2) return;
    var paths = group.map(function (id) {
      var p = id.slice(id.indexOf(":") + 1);
      return p.split("/");
    });
    group.forEach(function (id, k) {
      var parts = paths[k];
      for (var n = 2; n <= parts.length; n++) {
        var tail = parts.slice(-n).join("/");
        var clash = paths.some(function (q, j) {
          return j !== k && q.slice(-n).join("/") === tail;
        });
        if (!clash) return UNIQUE.set(id, tail);
      }
    });
  });
}

export function shortId(id) {
  var s = String(id || "");
  return UNIQUE.get(s) || baseName(s);
}

// A product with no entity yet (its records are not loaded) takes the spelling the portal's own
// track prose uses for it, so "openfga" still reads "OpenFGA".
export function productName(D: ReportData, id, titles?: Record<string, string | null>) {
  var t = titles && titles[id];
  if (t && t !== id) return t;
  var s = shortId(id);
  var re = new RegExp("(^|[^\\w])(" + s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&") + ")(?![\\w])", "i");
  var tracks = Object.values(D.tracks || {}) as { title?: string; description?: string }[];
  for (var i = 0; i < tracks.length; i++) {
    var m = ((tracks[i].title || "") + " " + (tracks[i].description || "")).match(re);
    if (m && m[2] !== m[2].toLowerCase()) return m[2];
  }
  return s;
}

export function isTop(D: ReportData, name, level) {
  var levels = ((D.scorecards || {})[name] || {}).levels || [];
  return !!level && level === levels[levels.length - 1];
}

// A repository standard whose only top level is the repository's level holds the repository there:
// that is a ceiling, not an achievement.
export function capsRepo(D: ReportData, name, level) {
  const rollup = D.repoRollupsByCard?.[name] ?? D.repoRollup ?? [];
  if (!rollup.includes(name)) return false;
  const result = repoLevel(D, rollup);
  return Boolean(result?.next && isTop(D, name, level) && level === result.floor);
}

export function title(D: ReportData, name) {
  var sc = (D.scorecards || {})[name] || {};
  return sc.title || name;
}
