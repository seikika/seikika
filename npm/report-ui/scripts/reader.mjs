// Repository operator entrypoint. Reads exports without opening a service or loading repository plugins.
import { execFileSync } from "node:child_process";
import { rmSync, mkdtempSync, readFileSync, writeFileSync, realpathSync, mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve, basename } from "node:path";
import { register } from "node:module";
import { fileURLToPath } from "node:url";
import { standalone } from "../../site/src/lib/report-edition.mjs";
register("./ts-resolve.mjs", import.meta.url);
const { capture, changes, finish, connections, network } = await import("../src/lib/portfolio.ts");

const { aggregateReport } = await import("../src/lib/federation.ts");
const { traceResult } = await import("../src/model/practices.ts");
const [action, file, key, name, entity] = process.argv.slice(2);
const read = path => JSON.parse(readFileSync(path, "utf8"));
const root = fileURLToPath(new URL("../../../", import.meta.url));

function first() {
  const cwd = realpathSync(file);
  const target = resolve(key);
  const portal = name || basename(cwd);
  if (!/^[a-zA-Z0-9][a-zA-Z0-9_.-]{0,99}$/.test(portal)) throw new Error("Supply a stable project name");
  // Keep the CLI, its connectors and the starter manifest outside the reviewed tree.
  const cli = process.env.SEIKIKA_BIN ? realpathSync(process.env.SEIKIKA_BIN) : join(root, "target/debug/seikika");
  const temp = mkdtempSync(join(tmpdir(), "seikika-reader-"));
  let data;
  try {
    execFileSync(cli, ["report", join(root, "examples/repo-portal-starter"), "-o", "web", "--out", temp],
    { cwd, stdio: ["ignore", "ignore", "inherit"] });
    data = read(join(temp, "report.json"));
  } finally {
    rmSync(temp, {recursive:true,force:true});
  }
  data.portalName = data.portal = portal;
  data.editionNote = "First look · Repository hygiene and Markdown links. No project commands ran. Tests, security and language quality are outside this sample.";
  const hygiene = Object.values(data.scores["repo-hygiene"] ?? {})[0];
  if (hygiene?.evidence?.["has-codeowners"]?.some(reason => reason.startsWith("no CODEOWNERS ")) &&
      ["has-codeowners","codeowners-catch-all","owners-are-teams"].every(rule => hygiene.rules[rule] === "fail"))
    data.editionNote += " One missing CODEOWNERS file accounts for three failed checks.";
  const html = standalone(data);
  mkdirSync(target);
  writeFileSync(join(target, "report.json"), JSON.stringify(data), { flag: "wx" });
  writeFileSync(join(target, "index.html"), html, { flag: "wx" });
  return { portal, report: join(target,"index.html"), scorecards: Object.keys(data.scorecards) };
}

// A copied link is a selector, never a network location. Verify the
// complete static edition before looking up any evidence in it.
async function investigate() {
  const { fingerprint, matchEdition } = await import("../src/lib/snapshot-identity.ts");
  const input = read(file);
  const edition = await fingerprint(input);
  if (action === "trace") {
    if (process.argv.length > 7) throw new Error("Expected trace REPORT [CARD [RULE [ENTITY]]]");
    return { edition:edition || null, answer:traceResult(aggregateReport(input),key,name,entity) };
  }
  const { parseHash } = await import("../src/lib/routes.ts");
  const { scopeReport } = await import("../src/lib/explore.ts");
  const { byRule } = await import("../src/lib/briefing.ts");
  if (!key || name !== undefined) throw new Error("Expected finding REPORT PINNED_LINK");
  const route = key.includes("#") ? key.slice(key.indexOf("#")) : key;
  const {mode,query:q} = parseHash(route);
  if (mode !== "overview" || q?.view !== "outcomes" || !q.card || !q.rule || !q.outcome || !q.entity || !q.edition)
    throw new Error("Supply a pinned Share finding link with the complete data ID");
  if (matchEdition(q.edition,edition) !== "match")
    throw new Error("Cannot match this report to the shared edition. Inspect the original report before acting.");
  const full = aggregateReport(input);
  if (q.scope && !Object.hasOwn(full.sources ?? {},q.scope)) throw new Error("Unknown publication scope");
  const data = scopeReport(full,q.scope ?? "");
  if (!Object.hasOwn(data.scorecards,q.card) ||
      !byRule(data,q.card,q.outcome).some(([rule,ids]) => rule === q.rule && ids.includes(q.entity)))
    throw new Error("The selected result does not support that claim");
  return { edition, answer:traceResult(data,q.card,q.rule,q.entity) };
}

function run() {
  if (action === "first" && file && key) return first();
  if (!file) throw new Error("Expected a report file or a checkout");
  if (action === "compare" && key) return changes(read(file), read(key));
  if (action === "trace" || action === "finding") return investigate();
  const data = read(file);
  if (action === "snapshot" && key) return capture(data,key);
  if (action === "relationships") return key ? connections(data,key) :
    network(data).map(({source,relation,target,pairs}) => ({ source, relation, target, count:pairs.size, example:pairs.values().next().value }));
  if (action === "campaigns") {
    const campaigns = data.campaigns ?? {};
    if (key && !Object.hasOwn(campaigns,key)) throw new Error("Unknown campaign");
    return Object.entries(campaigns).filter(([id]) => !key || key === id)
      .map(([id,c]) => ({ id, owner:c.owner, draft:c.draft, plan:finish(c) }));
  }
  throw new Error("Choose finding REPORT PINNED_LINK, trace REPORT [CARD [RULE [ENTITY]]], first CHECKOUT OUTPUT [NAME], relationships REPORT [ITEM], campaigns REPORT [NAME], snapshot REPORT LABEL or compare OLD NEW");
}

console.log(JSON.stringify(await run(),null,2));
