import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cp, mkdir, mkdtemp, readFile, rm, symlink } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";

import { compact, stage, verify } from "../../../examples/github-org-federation/publication.mjs";
import { checkOrganizationChildren } from "../../site/src/data/organization-children.mjs";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const binary = resolve(process.env.SEIKIKA_BIN ?? join(root, "target/debug/seikika"));
const scratch = await mkdtemp(join(tmpdir(), "seikika-federation-parity-"));
const key = 'child:["seikika/seikika"]';
const prefix = "@seikika%2Fseikika/";
const canonical = "repository:seikika/seikika";
const original = "repo:seikika/seikika";
const read = async path => JSON.parse(await readFile(path, "utf8"));
// The root plan must never leak into the example portals or their fixture reports.
const run = (...args) => {
  const env = { ...process.env };
  if (args[1] !== ".seikika") {
    delete env.SEIKIKA_INTERNAL_SELF_PLAN;
    delete env.SEIKIKA_INTERNAL_SELF_SHA256;
  }
  execFileSync(binary, args, { cwd: root, stdio: "inherit", env });
};
const output = process.env.SEIKIKA_FEDERATION_OUT ? resolve(process.env.SEIKIKA_FEDERATION_OUT) : join(scratch, "federated");
let vite;
try {
  const standalone = join(scratch, "standalone");
  const publication = process.env.SEIKIKA_SELF_REPORT ?? join(standalone, "report.json");
  if (!process.env.SEIKIKA_SELF_REPORT) {
    run("report", ".seikika", "--tree", "--skip", "runner,github-actions", "-o", "web", "--out", standalone);
  }
  const example = join(scratch, "examples/github-org-federation");
  await mkdir(join(scratch, "examples"));
  await cp(join(root, "examples/github-org-federation"), example, {
    recursive: true, filter: path => !path.endsWith("/publications"),
  });
  await symlink(join(root, "packages"), join(scratch, "packages"), "dir");
  await mkdir(join(example, "publications"));
  const staged = join(example, "publications/seikika.json");
  await stage(publication, staged);
  run("report", join(example, "public.yaml"), "--fixtures", "-o", "web", "--out", output);

  vite = await createServer({ root, configFile: false, server: { middlewareMode: true, ws: false }, appType: "custom" });
  const { aggregateReport, entitySourceKeys } = await vite.ssrLoadModule("/npm/report-ui/src/lib/federation.ts");
  const { assessmentIndex } = await vite.ssrLoadModule("/npm/report-ui/src/lib/assessments.ts");
  const { campaignStanding } = await vite.ssrLoadModule("/npm/report-ui/src/lib/campaigns.ts");
  const { relationHierarchy } = await vite.ssrLoadModule("/npm/ui-kit/src/hierarchy.ts");
  const nodes = ["core", "payments", "web", "shared", "isolated"].map(id => ({ id, label: "Team", href: "#" + id }));
  const graph = relationHierarchy(nodes, [
    { parent: "core", child: "payments" }, { parent: "core", child: "web" },
    { parent: "payments", child: "shared" }, { parent: "web", child: "shared" },
    { parent: "shared", child: "core" }, { parent: "isolated", child: "hidden" },
  ]);
  const pending = [...graph], visits = [];
  while (pending.length) {
    const row = pending.pop(); visits.push(row); pending.push(...(row.children ?? []));
  }
  assert.equal(visits.filter(row => row.context === "Reference").length, 2);
  assert.equal(new Set(visits.map(row => row.key)).size, visits.length);
  assert.deepEqual(new Set(visits.map(row => row.href)), new Set(["#core", "#payments", "#shared", "#web"]));
  const source = await read(publication);
  const snapshot = await read(join(output, "report.json"));
  const bytes = await readFile(staged);
  verify(snapshot, bytes);
  assert.throws(() => verify({ children: [] }, bytes), /available/);
  assert.throws(() => verify(snapshot, Buffer.from("stale")), /digest/);
  const rejected = { key: "seikika/seikika", error: "over limit" };
  assert.throws(() => verify({ children: [rejected] }, bytes), /over limit/);
  const published = snapshot.children.find(child => child.key === "seikika/seikika");
  assert.match(published.digest, /^[a-f0-9]{64}$/);
  const { actions, children, ...publicSource } = compact(source);
  assert.deepEqual(published.report, { ...publicSource, children });
  const parent = aggregateReport(snapshot);
  const monorepo = join(scratch, "component-report");
  run("report", "examples/nested-monorepo/.seikika", "--tree", "-o", "web", "--out", monorepo);
  const components = aggregateReport(await read(join(monorepo, "report.json")));
  assert.equal(components.scores["@payments/runtime/file-size"]["@payments/runtime/file-size:src/lib.rs"].level, "within-limit");
  assert.equal(components.scores["@web/file-size"]["@web/file-size:src/app.ts"].level, "none");
  const meta = components.scores["@payments/runtime/meta-rule"]["@payments/runtime/rule:app/file-size/within-limit"];
  assert.equal(meta.level, "gold");
  assert.equal(meta.rules["pins-both-outcomes"], "pass");
  assert.equal(meta.rules["boundary-fixtures"], "pass");
  assert.equal(components.scorecards["@web/meta-rule"], undefined);
  // Every intermediate portal can declare aliases in its own namespace.
  const small = (id, children = [], catalogAliases = []) => ({
    portal: id, catalog: { Repository: [id] }, scorecards: {}, scores: {}, children, catalogAliases,
  });
  let deep = small("leaf");
  const path = Array(24).fill("subgroup");
  for (const key of path) deep = small("group", [{ key, report: deep }]);
  const rule = (source, from, to) => ({ source, kind: "Repository", from, to });
  deep.catalogAliases = [rule(path, "leaf", "group")];
  const nested = aggregateReport(small("root", [{ key: "division", report: deep }],
    [rule(["division"], "group", "root")]));
  const leafSource = 'child:' + JSON.stringify(["division", ...path]);
  assert(nested.entityObservations.root.some(row => row.source === leafSource && row.original === "leaf"));
  assert.equal(nested.entityRedirects["@" + ["division", ...path, "leaf"].join("/")], "root");

  const table = path.map((_, i) => ({ parent: i, key: "subgroup", report: small(i === path.length - 1 ? "leaf" : "group") }));
  const indexed = aggregateReport({ ...small("root"), sourceTree: table,
    catalogAliases: [rule(path, "leaf", "root")] });
  assert.equal(indexed.entityRedirects["@" + [...path, "leaf"].join("/")], "root");

  const origins = { path: "connector:workspace" };
  const row = { fields: { path: "a" }, provenanceIndex: 0 };
  const packed = { ...small("a"), provenanceSets: [origins], entities: { a: row } };
  const wrapper = report => small("root", [{ key: "app", report }]);
  assert.deepEqual(aggregateReport(wrapper(packed)).entities["@app/a"].provenance, origins);
  for (const provenanceIndex of [-1, 0.5, 1, "0"]) {
    const invalid = { ...packed, entities: { a: { ...row, provenanceIndex } } };
    assert(aggregateReport(wrapper(invalid)).sources['child:["app"]'].error);
  }
  const owned = { ...small("a"), ownerSets: [{ owner: "group:a", source: "kind" }], views: { a: { ownerIndex: 0 } } };
  assert.deepEqual(aggregateReport(wrapper(owned)).views["@app/a"].owner, owned.ownerSets[0]);
  for (const ownerIndex of [-1, 0.5, 1, "0"]) {
    assert(aggregateReport(wrapper({ ...owned, views: { a: { ownerIndex } } })).sources['child:["app"]'].error);
  }
  // A compact publication keeps each edge once, and the viewer puts the other end back.
  const ends = { a: [], b: [{ from: "a", relation: "uses" }, { from: "c", relation: "uses" }], c: [] };
  const edges = { a: [{ relation: "uses", to: "b" }], b: [], c: [{ relation: "uses", to: "b" }] };
  const single = { ...small("a"), catalog: { Repository: ["a", "b", "c"] }, incomingFromOutgoing: true,
    entities: Object.fromEntries(Object.keys(ends).map(id => [id, { fields: {}, relations: { out: edges[id] } }])) };
  const restored = aggregateReport(wrapper(single)).entities;
  for (const [id, incoming] of Object.entries(ends)) {
    assert.deepEqual(restored["@app/" + id].relations.in, incoming.map(edge => ({ ...edge, from: "@app/" + edge.from })));
  }
  assert(aggregateReport(wrapper({ ...single, incomingFromOutgoing: undefined })).sources['child:["app"]'].error);
  const whole = compact(source);
  assert.equal(whole.incomingFromOutgoing, true, "every incoming edge of the self-report follows from an outgoing one");
  const [packedEntities, statedEntities] = [whole, source].map(report => aggregateReport(wrapper(report)).entities);
  // Compared one at a time, because the difference of two whole reports does not fit in memory.
  for (const [id, { relations }] of Object.entries(statedEntities)) {
    assert.deepEqual(packedEntities[id].relations, relations, id);
  }
  // One edge that does not follow from the others keeps them all.
  const odd = structuredClone(source);
  Object.values(odd.entities).find(entity => entity.relations).relations.in.push({ from: "nobody", relation: "uses" });
  assert.equal(compact(odd).incomingFromOutgoing, undefined);
  const inventory = new Set(["app"]);
  for (const envelope of [{ children: [{ key: "app" }] }, { sourceTree: [{ key: "app", parent: 0 }, { key: "team", parent: 1 }] }]) {
    checkOrganizationChildren(envelope, inventory);
    assert.throws(() => checkOrganizationChildren(envelope, new Set()), /public GitHub repository/);
  }

  const { scopeReport, explorerEntries, filterChoices, groupKey } = await vite.ssrLoadModule("/npm/report-ui/src/lib/explore.ts");
  const scoped = scopeReport(parent, key);
  const repository = explorerEntries(scoped).find(row => row.id === canonical);
  assert.equal(repository.source, key);
  assert.deepEqual(scoped.entities[canonical].fields, source.entities[original].fields);
  assert.deepEqual(parent.entities[canonical].fields, snapshot.entities[canonical].fields);
  const siblings = ["east", "west"].map(key => ({ key, title: "Engineering", report: {
    portal: "Engineering", scores: {}, scorecards: {}, catalog: { Team: ["team:core"], Service: ["service:api"] },
    entityOverview: { "team:core": { title: "Platform" } },
    entities: { "service:api": { fields: {}, relations: { in: [], out: [{ relation: "ownedBy", to: "team:core" }] } } },
  }}));
  const twins = aggregateReport({ portal: "Org", scores: {}, scorecards: {}, catalog: {}, children: siblings });
  const services = explorerEntries(twins).filter(row => row.kind === "Service");
  for (const dimension of ["source", "relation:ownedBy"]) {
    const choices = filterChoices(twins, services, dimension);
    assert.equal(new Set(choices.map(choice => choice.label)).size, 2);
    for (const choice of choices) assert.equal(services.filter(row => groupKey(twins, row, dimension) === choice.key).length, 1);
  }

  const local = aggregateReport(source);
  assert.equal(parent.sources[key].title, "Seikika for Seikika");
  assert.equal(parent.sources[key].error, undefined);
  const unmeasured = Object.values(parent.campaigns).find(campaign => campaign.title.startsWith("Review the organization portal"));
  assert.equal(campaignStanding(parent, unmeasured), "empty", "an unscored campaign cannot count as on target");
  // Tree reports already qualify component IDs with @. Nest the path once.
  const qualify = id => prefix + (id.startsWith("@") ? id.slice(1) : id);
  const counts = {};
  for (const section of ["tracks", "campaigns", "scorecards", "comparisons", "rubrics"]) {
    const ids = Object.keys(local[section] ?? {}).sort();
    assert(ids.length > 0, section);
    counts[section] = ids.length;
    assert.deepEqual(Object.keys(parent[section]).filter(id => id.startsWith(prefix)).sort(), ids.map(qualify).sort(), section);
  }
  counts.scorecards -= counts.comparisons;
  let total = 0;
  for (const [kind, ids] of Object.entries(local.catalog)) {
    for (const id of ids) {
      if (kind === "Action" && !source.catalog.Action?.includes(id)) continue;
      total++;
      const target = id === original ? canonical : qualify(id);
      assert(parent.catalog[kind]?.includes(target), `${kind} ${target} is missing from the catalog`);
      const path = local.entitySources?.[id]?.source;
      const expected = path?.startsWith("child:") ? "child:" + JSON.stringify(["seikika/seikika", ...JSON.parse(path.slice(6))]) : key;
      assert(entitySourceKeys(parent, target).includes(expected), `${kind} ${target} lost its source`);
      if (local.entities?.[id] && target !== canonical) {
        assert.deepEqual(parent.entities[target].provenance, local.entities[id].provenance, target);
      }
    }
  }
  counts.catalog = total;
  const childAssessments = assessmentIndex(parent).runs.filter(run => run.id.startsWith(prefix));
  const localAssessments = assessmentIndex(local).runs;
  counts.assessments = localAssessments.length;
  assert(counts.assessments > 0);
  assert.deepEqual(childAssessments.map(run => run.id).sort(), localAssessments.map(run => qualify(run.id)).sort());
  assert.equal(parent.catalog.Repository.filter(id => id === canonical || id.includes(original)).length, 1);
  assert.deepEqual(parent.entities[canonical], snapshot.entities[canonical], "child data cannot overwrite parent facts");
  assert.deepEqual(parent.entityObservations[canonical][0].detail.fields, source.entities[original].fields);
  assert.deepEqual(parent.scores["repo-hygiene"][canonical], snapshot.scores["repo-hygiene"][canonical]);
  assert.equal(parent.scores["repository-identity"][canonical].level, "silver");
  assert.equal(parent.scores[prefix + "maintainer-repo"][canonical].level, source.scores["maintainer-repo"][original].level);

  const sibling = { ...published, key: "other/project", title: "Other project" };
  const multiple = aggregateReport({ ...snapshot, children: [published, sibling] });
  assert(multiple.catalog.Repository.includes("@other%2Fproject/" + original), "equal unapproved identities stay distinct");
  assert.equal(multiple.comparisonSources["@other%2Fproject/" + Object.keys(local.comparisons)[0]], 'child:["other/project"]');
  const ambiguous = aggregateReport({ ...snapshot, catalogAliases: [...snapshot.catalogAliases,
    { ...snapshot.catalogAliases[0], to: "repository:seikika/ready" }] });
  assert(ambiguous.catalog.Repository.includes(prefix + original), "conflicting aliases keep both records visible");
  console.log("Seikika for Seikika federation parity", counts);
} finally {
  await vite?.close();
  await rm(scratch, { recursive: true, force: true });
}
