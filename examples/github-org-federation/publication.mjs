// Stage the reviewed Seikika self-report for use as a child, never as the standalone page.
import { createHash, randomUUID } from "node:crypto";
import { mkdir, readFile, rename, unlink, writeFile } from "node:fs/promises";
import { dirname } from "node:path";
import { isDeepStrictEqual } from "node:util";

const limit = 16 * 1024 * 1024;
const key = "seikika/seikika";
const id = "repo:" + key;

function requireSelf(report) {
  if (!report?.catalog?.Repository?.includes(id) || !report.scores?.["maintainer-repo"]?.[id]?.level) {
    throw new Error("Expected the Seikika repository and its maintainer score in the publication");
  }
}

const before = (a, b) => a < b ? -1 : a > b ? 1 : 0;

// An incoming edge repeats an outgoing one of the entity at its other end. The viewer can put
// them back only when all of them follow from the outgoing ones, in the report's own order.
function outgoingOnly(entities) {
  const incoming = new Map();
  for (const [from, { relations }] of Object.entries(entities)) {
    for (const { relation, to } of relations?.out ?? []) {
      if (!incoming.has(to)) incoming.set(to, []);
      incoming.get(to).push({ from, relation });
    }
  }
  const rest = {};
  for (const [name, entity] of Object.entries(entities)) {
    rest[name] = entity;
    if (!entity.relations) continue;
    const { in: stated, ...relations } = entity.relations;
    const derived = (incoming.get(name) ?? [])
      .sort((a, b) => before(a.relation, b.relation) || before(a.from, b.from));
    if (!isDeepStrictEqual(stated, derived)) return null;
    rest[name] = { ...entity, relations };
  }
  return rest;
}

export function compact(report) {
  requireSelf(report);
  // Only the outermost portal's composed navigation index is read. Keep source views,
  // children, scores and catalog edges. Share identical owners and per-field connector maps,
  // and keep each edge once.
  const { federated, ...child } = report;
  if (child.provenanceSets != null || child.ownerSets != null || child.incomingFromOutgoing) return child;
  // Nearly every entity has one of a few owners.
  const owners = new Map();
  const views = Object.entries(report.views ?? {}).map(([name, view]) => {
    if (!view.owner) return [name, view];
    const { owner, ...rest } = view;
    const signature = JSON.stringify(owner);
    if (!owners.has(signature)) owners.set(signature, owners.size);
    return [name, { ...rest, ownerIndex: owners.get(signature) }];
  });
  if (owners.size) {
    child.views = Object.fromEntries(views);
    child.ownerSets = [...owners.keys()].map(signature => JSON.parse(signature));
  }
  const groups = new Map();
  for (const [name, entity] of Object.entries(report.entities ?? {})) {
    if (!entity.provenance) continue;
    const signature = JSON.stringify(entity.provenance);
    if (!groups.has(signature)) groups.set(signature, []);
    groups.get(signature).push(name);
  }
  const sets = [];
  child.entities = { ...report.entities };
  for (const names of groups.values()) {
    if (names.length < 2) continue;
    const index = sets.push(report.entities[names[0]].provenance) - 1;
    for (const name of names) {
      const { provenance, ...detail } = report.entities[name];
      child.entities[name] = { ...detail, provenanceIndex: index };
    }
  }
  if (sets.length) child.provenanceSets = sets;
  const entities = outgoingOnly(child.entities);
  if (entities) {
    child.entities = entities;
    child.incomingFromOutgoing = true;
  }
  return child;
}

export async function stage(source, destination) {
  const raw = await readFile(source, "utf8");
  // Preserve integer evidence beyond the exact range of JavaScript numbers (Node 24).
  const report = JSON.parse(raw, (_, value, context) =>
    typeof value === "number" && !Number.isSafeInteger(value) ? JSON.rawJSON(context.source) : value);
  const data = Buffer.from(JSON.stringify(compact(report)));
  if (data.length > limit) {
    throw new Error(`Seikika child publication is ${data.length} bytes after compaction (maximum ${limit})`);
  }
  await mkdir(dirname(destination), { recursive: true });
  const temporary = destination + "." + randomUUID();
  await writeFile(temporary, data, { flag: "wx" });
  try {
    await rename(temporary, destination);
  } catch (error) {
    await unlink(temporary);
    throw error;
  }
  console.log(`Seikika child publication: ${Buffer.byteLength(raw)} → ${data.length} bytes (${limit - data.length} spare)`);
}

export function verify(snapshot, bytes) {
  const children = [...(snapshot.children ?? []), ...(snapshot.sourceTree ?? []).filter(row => row.parent === 0)];
  const matches = children.filter(child => child.key === key);
  const child = matches[0];
  if (matches.length !== 1 || child.error || child.source?.error || !child.report) {
    throw new Error(`Expected one available ${key} publication: ${child?.error ?? child?.source?.error ?? matches.length}`);
  }
  if (child.digest !== createHash("sha256").update(bytes).digest("hex")) {
    throw new Error("Organization report does not contain the staged Seikika publication digest");
  }
  requireSelf(child.report);
}

if (import.meta.main) {
  const [mode, input, output] = process.argv.slice(2);
  if (mode === "stage") await stage(input, output);
  else if (mode === "verify") verify(JSON.parse(await readFile(input, "utf8")), await readFile(output));
  else throw new Error("Use stage SELF_JSON PUBLICATION or verify ORGANIZATION_JSON PUBLICATION");
}
