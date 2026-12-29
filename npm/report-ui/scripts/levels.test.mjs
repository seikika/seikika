import assert from "node:assert/strict";
import { register } from "node:module";
import test from "node:test";

register("./ts-resolve.mjs", import.meta.url);
const { aliasLevels, ownLevel, scoredNothing } = await import("../src/lib/levels.ts");
const { kindRated } = await import("../src/lib/kinds.ts");
const { setAsideFor } = await import("../src/lib/roles.ts");

// Language is a standard; one standard with its own level names rates it, and a meta-standard on
// the language profile rates it too, on the standard ladder.
const D = {
  catalog: { Language: ["language:rust", "language:sql"] },
  kinds: { Language: { role: "standard" } },
  scorecards: {
    review: { kind: "Language", role: "standard", levels: ["reviewed", "checklisted", "standardized"] },
    profile: { kind: "Language", role: "meta", levels: ["bronze"] },
    idle: { kind: "Language", role: "standard", levels: ["bronze"] },
  },
  scores: {
    review: { "language:rust": { level: "standardized" }, "language:sql": { level: "checklisted" } },
    profile: { "language:rust": { level: "bronze" } },
    idle: { "language:rust": { level: "skipped" }, "language:sql": { level: "skipped" } },
  },
};
aliasLevels(D);

test("a trait scorecard contributes only on the kinds it actually scores", () => {
  const report = {
    ...D,
    catalog: { ...D.catalog, Library: ["library:client"] },
    scorecards: {
      ...D.scorecards,
      shared: { trait: "Reviewed", role: "standard", targetKinds: ["Language", "Library"], levels: ["gold"] },
      audit: { trait: "Documented", role: "meta", targetKinds: ["Library"], levels: ["bronze"] },
    },
    scores: {
      ...D.scores,
      shared: { "language:rust": { level: "skipped" }, "library:client": { level: "gold" } },
    },
  };
  assert.equal(ownLevel(report, "Language", "gold"), "standardized");
  assert.equal(kindRated(report, "Library"), true);
  assert.deepEqual(setAsideFor(report, "Library"), ["audit"]);
});

test("the only standard that rates a kind names its levels, past a meta-standard and a card that skips them all", () => {
  assert.equal(ownLevel(D, "Language", "gold"), "standardized");
  assert.equal(ownLevel(D, "Language", "silver", "review"), "checklisted");
});

test("a level read from the other side's scorecard keeps its own name", () => {
  assert.equal(ownLevel(D, "Language", "bronze", "profile"), "bronze");
});

test("a scorecard that has scored nothing is told from one that leaves an entity out", () => {
  const D = { scores: { silent: { "crate:a": { level: "skipped" } }, some: { "crate:a": { level: "skipped" }, "crate:b": { level: "none" } } } };
  assert.equal(scoredNothing(D, "silent"), true);
  assert.equal(scoredNothing(D, "never-ran"), true);
  assert.equal(scoredNothing(D, "some"), false);
});
