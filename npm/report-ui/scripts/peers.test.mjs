import assert from "node:assert/strict";
import test from "node:test";
import { asNumber, factPeers, inferBetter, levelSpread, simpleCheck, thresholdsFor } from "../src/lib/peers.ts";

const D = {
  catalog: { crate: ["a", "b", "c", "d"] },
  entities: {
    a: { fields: { unwraps: 4, deps: ["x"], ci: { coverage: 90 } } },
    b: { fields: { unwraps: 12, deps: ["x", "y"], ci: { coverage: 70 } } },
    c: { fields: { unwraps: 40, deps: [] } },
    d: { fields: { name: "d" } },
  },
  scorecards: {
    rust: { title: "Rust crates", kind: "crate", levels: ["bronze", "silver"], rules: {
      few: { level: "bronze", check: "entity.unwraps <= 30", basis: "measured" },
      fewer: { level: "silver", check: "entity.unwraps < 10", basis: "measured" },
      slim: { level: "silver", check: "entity.deps.size() <= 1", basis: "measured" },
      covered: { level: "silver", check: "entity.ci.coverage >= 80", basis: "measured" },
      named: { level: "bronze", check: "has(entity.name)", basis: "measured" },
    } },
    skipped: { title: "Elsewhere", kind: "crate", levels: ["bronze"], rules: {
      tiny: { level: "bronze", check: "entity.unwraps <= 1", basis: "measured" },
    } },
  },
  scores: {
    rust: { b: { level: "bronze", rules: { few: "pass", fewer: "fail", slim: "fail", covered: "fail", named: "pass" } } },
    skipped: { b: { level: "skipped", rules: { tiny: "fail" } } },
  },
};

const of = field => id => { const f = D.entities[id]?.fields ?? {}; const [a, b] = field.split("."); return b ? f[a]?.[b] : f[a]; };

test("a list compares by its length and anything else but a number is not comparable", () => {
  assert.equal(asNumber([1, 2]), 2);
  assert.equal(asNumber(3.5), 3.5);
  assert.equal(asNumber("3"), undefined);
  assert.equal(asNumber(true), undefined);
});

test("only checks comparing one field with a number are thresholds", () => {
  assert.deepEqual(simpleCheck("entity.unwraps <= 30"), { field: "unwraps", size: false, op: "<=", at: 30 });
  assert.deepEqual(simpleCheck("entity.deps.size() > 2"), { field: "deps", size: true, op: ">", at: 2 });
  assert.equal(simpleCheck("entity.ci.coverage >= 80").field, "ci.coverage");
  assert.equal(simpleCheck("has(entity.name)"), null);
  assert.equal(simpleCheck("entity.a <= entity.b"), null);
});

test("thresholds come from the scorecards rating the entity, with whether it meets them", () => {
  const t = thresholdsFor(D, "b", "unwraps");
  assert.deepEqual(t.map(x => [x.rule, x.level, x.at, x.met]), [["few", "bronze", 30, true], ["fewer", "silver", 10, false]]);
  assert.deepEqual(thresholdsFor(D, "a", "unwraps"), [], "a scorecard without a score for the entity sets none");
});

test("the direction comes from agreeing inequalities, or an equality at the end of the range", () => {
  const t = (op, at) => ({ op, at, level: "bronze", rule: op + at, card: "c" });
  assert.equal(inferBetter([t("<=", 30), t("<", 10)], [1, 50]), "lower");
  assert.equal(inferBetter([t(">=", 80), t("==", 100)], [40, 100]), "higher");
  assert.equal(inferBetter([t(">", 0), t("==", 1)], [1, 3]), undefined, "== 1 is a target when values reach 3");
  assert.equal(inferBetter([t("<=", 3), t(">=", 1)], [1, 3]), undefined);
  assert.equal(inferBetter([t("==", 0)], [0, 4]), "lower");
  assert.equal(inferBetter([], [0, 4]), undefined);
});

test("a fact among its peers says where it stands, and a declared direction wins", () => {
  const unwraps = factPeers(D, "b", "crate", { field: "unwraps", label: "Unwraps", type: "integer", featured: true }, "crates", of("unwraps"));
  assert.deepEqual(unwraps.values, [4, 12, 40]);
  assert.equal(unwraps.better, "lower");
  assert.equal(unwraps.betterFrom, "checks");
  assert.equal(unwraps.words, "better than 33% of crates");
  const deps = factPeers(D, "b", "crate", { field: "deps", label: "Deps", type: "list", featured: true, better: "higher" }, "crates", of("deps"));
  assert.equal(deps.value, 2);
  assert.equal(deps.betterFrom, "declared");
  assert.equal(deps.words, "best of 3");
  assert.equal(factPeers(D, "d", "crate", { field: "unwraps", label: "U", type: "integer", featured: true }, "crates", of("unwraps")), null);
});

test("the level spread counts each level and says who is ahead", () => {
  const scores = { a: { level: "none" }, b: { level: "bronze" }, c: { level: "silver" }, d: { level: "silver" }, e: { level: "skipped" } };
  const b = levelSpread(scores, ["bronze", "silver"], "b");
  assert.deepEqual(b.counts.map(c => c.n), [1, 1, 2]);
  assert.equal(b.total, 4);
  assert.equal(b.words, "2 of 4 ahead");
  assert.equal(levelSpread(scores, ["bronze", "silver"], "c").words, "top, with 1 others".replace("1 others", "1 other"));
  assert.equal(levelSpread(scores, ["bronze", "silver"], "e"), null);
  assert.equal(levelSpread({ a: { level: "gold" } }, ["gold"], "a"), null);
  assert.equal(levelSpread({ a: { level: "gold" }, b: { level: "gold" } }, ["gold"], "a").words, "same as all 2");
});
