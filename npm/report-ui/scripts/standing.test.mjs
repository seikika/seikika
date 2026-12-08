import assert from "node:assert/strict";
import { register } from "node:module";
import test from "node:test";

register("./ts-resolve.mjs", import.meta.url);
const { OUTCOME_WORDS, cardStanding, fixFor, ladderOf, outcomeOf, rungTone, rungWords, standingSentence } = await import("../src/lib/standing.ts");
const standingsOf = (D, S, id, cards) => cards.map(n => cardStanding(D, S, id, n));

// A crate rated by a tool-checked scorecard whose bronze checks did not run, and an agent-judged one
// it holds bronze on, as in Seikika's own report.
const rust = {
  title: "Rust crates", kind: "Crate", levels: ["bronze", "silver", "gold"], rules: {
    docs: { level: "bronze", basis: "measured" },
    clippy: { level: "bronze", basis: "measured" },
    tests: { level: "bronze", basis: "measured" },
    complexity: { level: "silver", basis: "measured" },
    short: { level: "gold", basis: "measured" },
    unwraps: { level: "gold", basis: "measured" },
  },
};
const review = {
  title: "Crates, reviewed by agents", kind: "Crate", levels: ["bronze", "silver", "gold"], rules: {
    findings: { level: "bronze", basis: "judged" },
    assessed: { level: "silver", basis: "judged" },
    doubts: { level: "gold", basis: "judged" },
  },
};
const coverage = { title: "Line coverage", kind: "Crate", levels: ["bronze"], rules: { covered: { level: "bronze", basis: "measured" } } };
const D = {
  scorecards: { rust, review, coverage },
  scores: {
    rust: {
      "crate:cli": { level: "silver", rules: { docs: "pass", clippy: "unknown", tests: "unknown", complexity: "pass", short: "fail", unwraps: "pass" } },
      "crate:api": { level: "gold", rules: { docs: "pass", clippy: "pass", tests: "pass", complexity: "pass", short: "pass", unwraps: "pass" } },
    },
    review: {
      "crate:cli": { level: "bronze", rules: { findings: "pass", assessed: "fail", doubts: "fail" }, evidence: { doubts: "not assessed yet" } },
    },
    coverage: { "crate:cli": { level: "skipped", rules: { covered: "skipped" } } },
  },
};
const S = { kindOf: { "crate:cli": "Crate", "crate:api": "Crate" } };
const titles = name => D.scorecards[name].title;

test("each outcome has a distinct label wherever the report shows one rule", () => {
  assert.deepEqual(OUTCOME_WORDS, { pass: "passes", fail: "fails", unrun: "didn't run", review: "awaiting review" });
});

test("a check that didn't run, or a judged rule nobody reviewed, is neither a pass nor a fail", () => {
  const cli = D.scores.rust["crate:cli"];
  assert.equal(outcomeOf(rust, cli, "docs", false), "pass");
  assert.equal(outcomeOf(rust, cli, "clippy", false), "unrun");
  assert.equal(outcomeOf(rust, cli, "short", false), "fail");
  const judged = D.scores.review["crate:cli"];
  assert.equal(outcomeOf(review, judged, "doubts", false), "review", "a judged failure whose evidence says no review exists");
  assert.equal(outcomeOf(review, judged, "assessed", false), "fail");
  assert.equal(outcomeOf(review, judged, "findings", true), "review", "a judged pass on an entity no agent has assessed");
  assert.equal(outcomeOf(coverage, D.scores.coverage["crate:cli"], "covered", false), null, "a skipped rule does not apply");
});

test("the ladder groups checks by level, lowest first, and says each level's outcome", () => {
  const ladder = ladderOf(rust, D.scores.rust["crate:cli"], false);
  assert.deepEqual(ladder.map(r => r.level), ["bronze", "silver", "gold"]);
  assert.deepEqual(ladder[0].rules.map(r => [r.rule, r.outcome]), [["clippy", "unrun"], ["docs", "pass"], ["tests", "unrun"]]);
  assert.equal(rungWords(ladder[0]), "2 didn't run");
  assert.equal(rungWords(ladder[1]), "passes");
  assert.equal(rungWords(ladder[2]), "1 fails");
  assert.deepEqual(ladder.map(rungTone), ["unrun", "pass", "fail"]);
  assert.equal(rungWords(ladderOf(rust, D.scores.rust["crate:api"], false)[0]), "all 3 pass");
});

test("the ladder describes empty, failed and pending levels separately", () => {
  const [empty, pending, failed] = ladderOf(
    { levels: ["bronze", "silver", "gold"], rules: {
      extra: { level: "silver", basis: "judged" },
      docs: { level: "gold", basis: "measured" },
      other: { level: "gold", basis: "measured" },
      skipped: { level: "bronze", basis: "measured" },
    } },
    { rules: { skipped: "skipped", extra: "pass", docs: "fail", other: "fail" } },
    true,
  );
  assert.deepEqual([rungWords(empty), rungTone(empty)], ["no checks", "pass"]);
  assert.deepEqual([rungWords(pending), rungTone(pending)], ["1 awaiting review", "review"]);
  assert.deepEqual([rungWords(failed), rungTone(failed)], ["2 fail", "fail"]);
});

test("a rule outside the ladder sits on a rung of its own, after the levels", () => {
  const sc = { ...rust, rules: { ...rust.rules, extra: { basis: "measured" } } };
  const ladder = ladderOf(sc, { level: "gold", rules: { extra: "fail" } }, false);
  assert.deepEqual(ladder.map(r => r.level), ["bronze", "silver", "gold", ""]);
});

test("each scorecard stands on its own: held, top, unconfirmed or out of scope", () => {
  assert.deepEqual(
    standingsOf(D, S, "crate:cli", ["rust", "review", "coverage"]).map(s => [s.name, s.state, s.reason ?? "", s.unrun, s.pass, s.checks]),
    [["rust", "unconfirmed", "unrun", 2, 3, 6], ["review", "held", "", 0, 1, 3], ["coverage", "skipped", "", 0, 0, 0]],
  );
  assert.equal(cardStanding(D, S, "crate:api", "rust").state, "top");
  const unassessed = { ...D, unassessed: { review: ["crate:cli"] } };
  assert.deepEqual([cardStanding(unassessed, S, "crate:cli", "review").state, cardStanding(unassessed, S, "crate:cli", "review").reason], ["unconfirmed", "review"]);
});

test("the verdict names the level held, then what is not confirmed and why", () => {
  const cli = standingsOf(D, S, "crate:cli", ["review", "rust", "coverage"]);
  assert.equal(standingSentence(cli, titles),
    "Bronze on Crates, reviewed by agents. Rust crates can't be confirmed yet: 2 checks didn't run in this build. If they pass, it's Silver there.");
  assert.equal(standingSentence(standingsOf(D, S, "crate:api", ["rust"]), titles), "Gold, the top level, on Rust crates.");
  assert.equal(standingSentence([], titles), "");
});

test("a level shared by top and held standings has no top-level label", () => {
  const sameLevel = [
    { name: "Ownership", state: "top", rung: "silver" },
    { name: "Readiness", state: "held", rung: "silver" },
  ];
  assert.equal(standingSentence(sameLevel, name => name), "Silver on Ownership and Readiness.");
});

test("with more than three scorecards the verdict counts them instead of naming each", () => {
  const s = (name, state, rung, extra = {}) => ({ name, state, level: rung, rung, unrun: 0, pass: 0, checks: 0, ...extra });
  const many = [s("a", "held", "bronze"), s("b", "held", "bronze"), s("c", "none", "none"), s("d", "unconfirmed", "silver", { reason: "unrun", unrun: 1 }), s("e", "skipped", "skipped")];
  assert.equal(standingSentence([s("a", "top", "gold"), s("b", "held", "bronze"), s("c", "held", "bronze"), s("d", "held", "gold")], n => n), "Gold on 2 and Bronze on 2 of 4 scorecards.");
  assert.equal(standingSentence(many, n => n), "Bronze on 2 of 4 scorecards. No level yet on 1 scorecard. 1 scorecard can't be confirmed yet.");
});

test("three scorecards name the missing and pending results, with a singular unrun check", () => {
  const none = { name: "Ownership", state: "none", level: "none" };
  const judged = { name: "Design", state: "unconfirmed", reason: "review", level: "gold", rung: "gold" };
  const unrun = { name: "Rust", state: "unconfirmed", reason: "unrun", level: "silver", rung: "silver", unrun: 1 };
  assert.equal(standingSentence([none, judged, unrun], name => name),
    "No level yet on Ownership. Design shows Gold, unconfirmed until an agent reviews it. Rust can't be confirmed yet: 1 check didn't run in this build. If it passes, it's Silver there.");
  assert.equal(standingSentence([{ ...unrun, level: "none" }], name => name),
    "Rust can't be confirmed yet: 1 check didn't run in this build.");
});

test("no score and no rule outcomes produce an empty standing", () => {
  const data = { scorecards: { rust }, scores: { rust: { "crate:cli": { level: "none" } } } };
  const score = data.scores.rust["crate:cli"];
  assert.equal(outcomeOf(rust, score, "docs", false), null);
  assert.deepEqual(cardStanding(data, S, "crate:cli", "rust"),
    { name: "rust", state: "none", level: "none", rung: "none", unrun: 0, pass: 0, checks: 0 });
});

test("a fix names the entity where the rule's text has a placeholder", () => {
  assert.equal(fixFor("Run `seikika assess brief crate:<name>`.", "crate:cli"), "Run `seikika assess brief crate:cli`.");
  assert.equal(fixFor("Add tests.", undefined), "Add tests.");
});
