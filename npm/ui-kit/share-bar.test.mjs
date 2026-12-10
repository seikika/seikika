import assert from "node:assert/strict";
import test from "node:test";
import { categoryColor, formatShare, safeColor, segmentName, shareSegments, shareSummary } from "./src/share-bar.ts";

test("parts sort largest first and drop those with no share", () => {
  const s = shareSegments([{ label: "Go", share: 4 }, { label: "Rust", share: 70, color: "#dea584" }, { label: "Prose", share: 0 }]);
  assert.deepEqual(s.map(p => p.label), ["Rust", "Go"]);
  assert.equal(s[0].color, "#dea584");
  // A part without a colour of its own takes the next categorical one.
  assert.equal(s[1].color, categoryColor(0));
});

test("parts past max fold into one segment with their total", () => {
  const parts = Array.from({ length: 8 }, (_, i) => ({ label: "L" + i, share: 10 - i }));
  const s = shareSegments(parts, 4, "more");
  assert.equal(s.length, 4);
  assert.deepEqual(s[3], { label: "more", share: 25, color: "var(--color-line-strong)", rest: { count: 5 } });
  assert.match(shareSummary(s), /^L0 10%, L1 9%, L2 8%, 5 more 25%$/);
  assert.deepEqual(shareSegments(parts, 4).map(segmentName), ["L0", "L1", "L2", "5 others"], "the legend and the summary name the rest alike");
});

test("the kept part is never folded, and one part is never folded alone", () => {
  const parts = Array.from({ length: 8 }, (_, i) => ({ label: "L" + i, share: 10 - i }));
  assert.deepEqual(shareSegments(parts, 4, "Other", "L6").map(segmentName), ["L0", "L1", "L6", "5 other"]);
  assert.deepEqual(shareSegments(parts.slice(0, 2), 1).map(p => p.label), ["L0", "L1"]);
});

test("only hex colours reach a style attribute", () => {
  assert.equal(safeColor("#abc"), "#abc");
  assert.equal(safeColor("#A1B2C3"), "#A1B2C3");
  assert.equal(safeColor("red;background:url(x)"), undefined);
  assert.equal(safeColor(null), undefined);
  const [s] = shareSegments([{ label: "X", share: 50, color: "url(javascript:1)" }]);
  assert.equal(s.color, categoryColor(0));
});

test("shares are clamped and read in words", () => {
  const [s] = shareSegments([{ label: "X", share: 140 }]);
  assert.equal(s.share, 100);
  assert.equal(formatShare(0.04), "0.04%", "below 0.1%, to a hundredth, as the language connector reports it");
  assert.equal(formatShare(0.004), "<0.01%");
  assert.equal(formatShare(71.24), "71.2%");
});

test("a part below 0.1% still counts in the rest", () => {
  const parts = [{ label: "A", share: 90 }, { label: "B", share: 9.9 }, { label: "C", share: 0.05 }, { label: "D", share: 0.05 }];
  const s = shareSegments(parts, 2, "Other");
  assert.deepEqual(s.map(p => [p.label, p.share, p.rest?.count]), [["A", 90, undefined], ["Other", 10, 3]]);
});
