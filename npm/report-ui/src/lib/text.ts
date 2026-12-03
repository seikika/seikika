import type { ReportData } from "../types";
import { el, enc, link } from "./dom";
import { title } from "./rings";

// Manifest prose (a rule's fix) marks code with backticks.
// Decision ids belong in a standard's links, not in the sentence a reader is reading.
// A parenthetical made only of citations a reader can't resolve here: decision, question and
// lesson ids, doc paths and plan sections. The standard's links carry the sources.
export var CITATION = "(?:D\\d+|D0[0-9A-Z]{20,}|Q\\d+|lessons? L\\d+(?: and L\\d+)?|plan §[\\d.]+|[\\w./-]+\\.md(?:#[\\w-]+| §[\\d.]+)?(?: for [a-z ]+)?|step \\d+)";
export var DECISION_REFS = new RegExp("\\s*\\(" + CITATION + "(?:[,;] ?" + CITATION + ")*\\)", "g");
export function prose(s) {
  return String(s || "").replace(DECISION_REFS, "");
}

// Words a standard's own prose uses that a reader outside the project would have to look up.
export var GLOSSARY = {
  ratchet: "The CI gate that compares each build with the committed results and fails when any score falls.",
  cel: "Common Expression Language: the small expression language a rule's check is written in.",
  fixture: "A sample input in the scorecard's tests, built to pass or to fail a rule, so the rule is shown to decide both ways.",
  harness: "The program that runs something: an agent harness (such as Claude Code, Cursor or Codex) runs an agent, and a benchmark harness runs and times the products it compares.",
};
export var GLOSS_RE = /\b(ratchet|CEL|fixtures?|harness)\b/i;

export function glossed(text) {
  var m = GLOSS_RE.exec(text);
  if (!m) return [text];
  var word = m[1].toLowerCase();
  var def = GLOSSARY[word] || GLOSSARY[word.replace(/s$/, "")];
  if (!def || (word === "cel" && m[1] !== "CEL")) return [text];
  // Focusable, with the definition in the accessible name, so keyboard and touch readers reach it too.
  var term = el("abbr", { className: "gloss", tabIndex: 0 }, m[1], el("span", { className: "sr", textContent: " (" + def + ")" }));
  term.dataset.tip = def;
  return [text.slice(0, m.index), term, text.slice(m.index + m[1].length)];
}

export function rich(s) {
  var first = true;
  return prose(s)
    .split("`")
    .flatMap(function (part, i) {
      if (i % 2) return [el("code", { textContent: part })];
      if (!first) return [part];
      var out = glossed(part);
      if (out.length > 1) first = false;
      return out;
    });
}

// Prose that names another scorecard by id links to it under its title, so the reader needn't decode ids.
export function richCards(D: ReportData, s, self) {
  return rich(s).flatMap(function (part) {
    if (typeof part !== "string") return [part];
    return part.split(/([a-z0-9]+(?:-[a-z0-9]+)+)/).map(function (bit, i) {
      return i % 2 && bit !== self && (D.scorecards || {})[bit] ? link("scorecard/" + enc(bit), "", title(D, bit)) : bit;
    });
  });
}

/** One piece of manifest prose: plain text, backticked code, a glossary term, or another scorecard's title. */
export type RichSegment =
  | { kind: "text"; text: string }
  | { kind: "code"; text: string }
  | { kind: "gloss"; text: string; def: string }
  | { kind: "card"; name: string; text: string };

/** The first glossary term in `text` split out, as `glossed` does, but as data. */
function glossSegments(text: string): RichSegment[] {
  var m = GLOSS_RE.exec(text);
  if (!m) return [{ kind: "text", text }];
  var word = m[1].toLowerCase();
  var def = GLOSSARY[word] || GLOSSARY[word.replace(/s$/, "")];
  if (!def || (word === "cel" && m[1] !== "CEL")) return [{ kind: "text", text }];
  return [
    { kind: "text", text: text.slice(0, m.index) },
    { kind: "gloss", text: m[1], def },
    { kind: "text", text: text.slice(m.index + m[1].length) },
  ];
}

/**
 * Manifest prose as segments: decision citations removed, backticks as code, the first glossary
 * term marked. With `data`, a scorecard id in the text becomes that scorecard's title, except `self`.
 */
export function richSegments(s: unknown, data?: ReportData, self?: string): RichSegment[] {
  var first = true;
  var out: RichSegment[] = [];
  prose(s)
    .split("`")
    .forEach(function (part, i) {
      if (i % 2) return out.push({ kind: "code", text: part });
      var pieces: RichSegment[] = [{ kind: "text", text: part }];
      if (first) {
        pieces = glossSegments(part);
        if (pieces.length > 1) first = false;
      }
      pieces.forEach(function (piece) {
        if (piece.kind !== "text" || !data) return out.push(piece);
        piece.text.split(/([a-z0-9]+(?:-[a-z0-9]+)+)/).forEach(function (bit, j) {
          if (j % 2 && bit !== self && (data.scorecards || {})[bit]) out.push({ kind: "card", name: bit, text: title(data, bit) });
          else out.push({ kind: "text", text: bit });
        });
      });
    });
  return out.filter(function (seg) {
    return seg.kind !== "text" || seg.text !== "";
  });
}
