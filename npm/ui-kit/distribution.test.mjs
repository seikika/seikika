import assert from "node:assert/strict";
import test from "node:test";
import { beats, binsFor, chooseShape, density, dotsFor, scaleFor, skewed, standingWords } from "./src/distribution.ts";

const range = n => Array.from({ length: n }, (_, i) => i);

test("dots while each member can be one, bars for few distinct values, a curve otherwise", () => {
  assert.equal(chooseShape(range(21)), "dots");
  assert.equal(chooseShape([...range(40)].map(i => i % 3)), "bars");
  assert.equal(chooseShape(range(52)), "curve");
  assert.equal(chooseShape(range(52), "bars"), "bars");
});

test("a long tail switches the scale to log, and negative values never do", () => {
  assert.equal(skewed([1, 2, 3, 4, 500]), true);
  assert.equal(skewed([1, 2, 3, 4, 5]), false);
  assert.equal(skewed([-5, 1, 2, 300]), false);
});

test("the scale spans the thresholds as well as the values", () => {
  const s = scaleFor([10, 20], [{ at: 40, level: "silver" }], 106, 3);
  assert.equal(s.x(10), 3);
  assert.equal(s.x(40), 103);
});

test("which peers a value beats follows the better direction", () => {
  assert.equal(beats(5, 9, "lower"), true);
  assert.equal(beats(5, 9, "higher"), false);
  assert.equal(beats(5, 3), true);
});

test("bins count every value and mark the beaten ones and the value's own bin", () => {
  const values = [1, 2, 3, 4, 5, 6];
  const bins = binsFor(values, 5, scaleFor(values, [], 100), 3, "lower");
  assert.deepEqual(bins.map(b => b.count), [2, 2, 2]);
  assert.deepEqual(bins.map(b => b.beaten), [0, 0, 1]);
  assert.deepEqual(bins.map(b => b.mine), [false, false, true]);
});

test("dots pile one per member, and give up when a pile cannot fit", () => {
  const values = [1, 1, 1, 2, 3];
  const dots = dotsFor(values, 2, scaleFor(values, [], 168), 168, 38);
  assert.equal(dots.length, 5);
  assert.equal(dots.filter(d => d.mine).length, 1);
  assert.ok(dots[1].cy < dots[0].cy, "the second dot in a bin sits above the first");
  assert.equal(dotsFor(new Array(30).fill(1), 1, scaleFor([1], [], 168), 168, 38), null);
});

test("the density peaks where the values cluster", () => {
  const values = [1, 1, 1, 1, 9];
  const d = density(values, scaleFor(values, [], 100), 20);
  assert.equal(d.length, 21);
  assert.ok(d[0] > d[20]);
});

test("the words name ties, and the best and worst, plainly", () => {
  assert.equal(standingWords([0, 0, 0], 0, "commands"), "same as all 3 commands");
  assert.equal(standingWords([1, 2, 3, 4], 3, "crates"), "higher than 50% of crates");
  assert.equal(standingWords([1, 2, 3, 4], 1, "crates"), "lowest of 4");
  assert.equal(standingWords([1, 2, 4, 4], 4, "crates"), "highest, tied with 1");
  assert.equal(standingWords([1, 2, 3, 4], 4, "crates", "lower"), "worst of 4");
  assert.equal(standingWords([1, 2, 3, 4], 1, "crates", "lower"), "best of 4");
  assert.equal(standingWords([1, 1, 3, 4], 1, "crates", "lower"), "best, tied with 1");
  assert.equal(standingWords([1, 2, 3, 4, 5], 2, "crates", "lower"), "better than 60% of crates");
});
