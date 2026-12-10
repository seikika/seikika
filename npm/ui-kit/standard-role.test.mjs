import assert from "node:assert/strict";
import test from "node:test";
import { META_SUBJECT_KINDS, ROLE, ROLE_ICON, roleForEntity, roleFromId, scorecardRole } from "./src/standard-role.ts";

test("a scorecard on a rule is a meta-standard and a scorecard on a page is a standard", () => {
  assert.equal(scorecardRole({ kind: "Rule" }), "meta");
  assert.equal(scorecardRole({ kind: "Scorecard" }), "meta");
  assert.equal(scorecardRole({ kind: "SitePage" }), "standard");
  assert.equal(scorecardRole({ kind: "Crate" }), "standard");
  assert.equal(scorecardRole({ kind: "Product", compare: { subject: "seikika" } }), null);
  assert.equal(scorecardRole(undefined), null);
});

test("every meta subject kind is classified, and a review of the work is not", () => {
  for (const kind of META_SUBJECT_KINDS) assert.equal(scorecardRole({ kind }), "meta");
  assert.equal(scorecardRole({ kind: "Crate" }), "standard");
});

test("a rule entity follows its scorecard, and a page has no role", () => {
  const cards = {
    "meta-rule": { kind: "Rule" },
    "maintainer-site": { kind: "SitePage" },
    "review-crate": { kind: "Crate" },
  };
  assert.equal(roleFromId(cards, "rule:seikika/meta-rule/tested"), "meta");
  assert.equal(roleFromId(cards, "rule:seikika/maintainer-site/titled"), "standard");
  assert.equal(roleFromId(cards, "scorecard:seikika/meta-rule"), "meta");
  assert.equal(roleFromId(cards, "rule:seikika/review-crate/assessed"), "standard");
  assert.equal(roleFromId(cards, "site-page:npm/site/src/content/docs/concepts/scorecards.md"), null);
  assert.equal(roleForEntity({
    scorecards: cards,
    metaDetails: { "@scorecard:seikika/meta-rule": { kind: "Scorecard", name: "meta-rule" } },
  }, "@scorecard:seikika/meta-rule"), "meta");
});

test("the two marks use different words and different icons", () => {
  assert.equal(ROLE.standard.label, "Standard");
  assert.equal(ROLE.meta.label, "Meta-standard");
  assert.notEqual(ROLE.standard.detail, ROLE.meta.detail);
  assert.equal(ROLE_ICON.standard.length, 1);
  assert.equal(ROLE_ICON.meta[0].tag, "rect");
  assert.match(ROLE_ICON.meta[1].attrs.d, /M4 3\.2/);
  assert.match(ROLE_ICON.standard[0].attrs.d, /M3\.2 1\.5/);
});

test("tracks and campaigns take the role their scorecards share, and kinds follow the portal model", async () => {
  const { collectionRole, kindRole, META_KINDS } = await import("./src/standard-role.ts");
  assert.equal(collectionRole([{ kind: "Rule" }, { kind: "Scorecard" }]), "meta");
  assert.equal(collectionRole([{ kind: "Crate" }, { kind: "SitePage" }]), "standard");
  assert.equal(collectionRole([{ kind: "Rule" }, { kind: "Crate" }]), null);
  assert.equal(collectionRole([{ kind: "Product", compare: {} }]), null);
  assert.equal(collectionRole([]), null);
  for (const kind of META_KINDS) assert.equal(kindRole(kind), "meta");
  assert.equal(kindRole("Crate"), "standard");
  assert.equal(kindRole(undefined), null);
});

test("a report's own marks decide the role, and names decide only without them", async () => {
  const { kindRole, modelPart } = await import("./src/standard-role.ts");
  // A scorecard on a campaign rates part of the model, as the core says.
  assert.equal(scorecardRole({ kind: "Campaign" }), "meta");
  assert.equal(scorecardRole({ kind: "Campaign", role: "standard" }), "standard");
  assert.equal(scorecardRole({ kind: "Program", role: "meta" }), "meta");
  assert.equal(scorecardRole({ kind: "Program", role: "meta", compare: {} }), null);
  assert.equal(scorecardRole({ role: "standard" }), "standard");
  assert.equal(scorecardRole({ role: "meta" }), "meta");
  assert.equal(scorecardRole({ role: "meta", compare: {} }), null);
  const kinds = { Program: { model: "campaign" }, Track: { model: null }, Crate: { model: null }, Scorecard: {} };
  assert.equal(modelPart("Program", kinds), "campaign");
  assert.equal(kindRole("Program", kinds), "meta");
  // A portal's own kind named Track that no describer feeds is work.
  assert.equal(kindRole("Track", kinds), "standard");
  assert.equal(kindRole("Crate", kinds), "standard");
  // A kind without the mark, from an older report or one the report adds itself, goes by name.
  assert.equal(modelPart("Scorecard", kinds), "scorecard");
  assert.equal(modelPart("Rule", kinds), "rule");
  assert.equal(modelPart(undefined, kinds), null);
});

test("a kind that holds records about the standards is meta without being part of the model", async () => {
  const { kindRole, modelPart } = await import("./src/standard-role.ts");
  // meta-scoring declares Waiver and Finding with `role: meta` (D01M99MSSYG6AVHB0KMES4WRTK9).
  const kinds = { Waiver: { model: null, role: "meta" }, Finding: { model: null, role: "meta" }, Component: { model: null } };
  assert.equal(kindRole("Waiver", kinds), "meta");
  assert.equal(kindRole("Finding", kinds), "meta");
  assert.equal(modelPart("Waiver", kinds), null);
  assert.equal(kindRole("Component", kinds), "standard");
  // The report marks the scorecards on them too.
  assert.equal(scorecardRole({ kind: "Waiver", role: "meta" }), "meta");
});

test("the kinds the core declares in every portal are listed with the model", async () => {
  const { kindRole } = await import("./src/standard-role.ts");
  const kinds = { Action: { model: null, reserved: true }, User: { model: null, reserved: true }, Group: { model: null, reserved: true }, Service: { model: null } };
  for (const kind of ["Action", "User", "Group"]) assert.equal(kindRole(kind, kinds), "meta");
  assert.equal(kindRole("Service", kinds), "standard");
});

test("a reserved kind the core marks standard describes the work", async () => {
  const { kindRole } = await import("./src/standard-role.ts");
  // Language and Unit (D01M9EKW8TNHM234TH7H35BRR3J).
  const kinds = { Language: { model: null, reserved: true, role: "standard" }, Unit: { model: null, reserved: true, role: "standard" }, Action: { model: null, reserved: true } };
  assert.equal(kindRole("Language", kinds), "standard");
  assert.equal(kindRole("Unit", kinds), "standard");
  assert.equal(kindRole("Action", kinds), "meta");
  // A model kind stays meta whatever its role says.
  assert.equal(kindRole("Scorecard", { Scorecard: { model: "scorecard", role: "standard" } }), "meta");
});
