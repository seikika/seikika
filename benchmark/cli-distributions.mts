// Node 24, Linux x86-64. Run from the checkout root. See benchmark/proposals.json.
import assert from "node:assert/strict";
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { setTimeout } from "node:timers/promises";
import { lstatSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { isDeepStrictEqual as equal } from "node:util";

type Sample = { us: number, result: unknown };
function passes(base: Sample[], candidate: Sample[], bytes: number, limit: number) {
  const valid = (s: Sample) => Number.isSafeInteger(s.us) && s.us > 0 && s.result != null;
  if (base.length !== 48 || candidate.length !== 48 || !Number.isSafeInteger(bytes) ||
      bytes <= 0 || bytes > limit || !base.every(valid) || !candidate.every(valid) ||
      !candidate.every((s, i) => equal(s.result, base[i].result))) return false;
  const losses = candidate.filter(({ us }, i) => us > Math.max(base[i].us * 1.2, base[i].us + 2000));
  // Reject a catastrophic tail even if it affects fewer than 36 pairs.
  const sorted = (s: Sample[]) => s.map(row => row.us).toSorted((a, b) => a - b);
  const old = sorted(base), next = sorted(candidate);
  const median = (a: number[]) => (a[23] + a[24]) / 2;
  return losses.length < 36 &&
    median(next) <= Math.max(median(old) * 1.2, median(old) + 2000) &&
    next[45] <= Math.max(old[45] * 2, old[45] + 10000);
}

function controls() {
  for (const hosted of [false, true]) {
    const caps = previousInstall(true, hosted);
    for (const limit of Object.values(caps)) {
      assert.ok(fits(limit, limit, 10, 10));
      assert.ok(!fits(limit + 1, limit, 9, 10));
      assert.ok(!fits(limit, limit, 11, 10));
    }
    assert.deepEqual(previousInstall(false, hosted), prior);
  }
  const base = Array(48).fill({ us: 10000, result: [1] });
  const slow = { us: 13000, result: [1] };
  const slower = base.map((s, i) => i < 36 ? slow : s);
  assert.ok(passes(base, base.with(0, slow), 100, 100));
  assert.ok(!passes(base, base.map((s, i) => i < 4 ? { ...s, us: 3000000 } : s), 100, 100));
  return {
    slow: passes(base, slower, 100, 100),
    missing: passes(base, base.slice(1), 100, 100),
    equal: passes(base, base, 100, 100),
    oversized: passes(base, base, 101, 100),
    wrong: passes(base, base.with(47, { us: 1, result: [] }), 100, 100),
  };
}

const roles = ["lite", "client", "packages", "server", "local", "standard", "complete"];
const binaries: Record<string, string> = {};
const env = { PATH: process.env.PATH, HOME: process.env.HOME, LANG: "C", NO_PROXY: "*" };
function invoke(role: string, args: string[], status = 0) {
  const start = process.hrtime.bigint();
  const out = spawnSync(binaries[role], args, { env, encoding: "utf8", timeout: 30000, maxBuffer: 8 << 20 });
  const us = Number((process.hrtime.bigint() - start) / 1000n);
  assert.equal(out.status, status, [role, ...args, out.stderr, out.error].join(" "));
  return { us, output: out.stdout };
}

type Entry = { externalId: string, kind: string, data: {
  name: string, args: { name: string }[], mcpTool: string | null, inputSchema: unknown, cliCommands?: string[],
} };
function inventory(role: string): Entry[] {
  const rows = invoke(role, ["describe"]).output.trim().split("\n").map(line => JSON.parse(line));
  assert.equal(new Set(rows.map(r => r.externalId)).size, rows.length);
  return rows;
}

const packages = ["install", "vendor", "template import"];
const hosting = ["serve", "push", "token create", "token revoke", "token list", "contract migrate", "contract verify"];
function contracts() {
  const all = inventory("standard");
  const commands = all.filter(e => e.kind === "command");
  const tools = all.filter(e => e.kind === "mcp-tool");
  assert.ok(commands.length >= 72 && tools.length >= 28);
  assert.deepEqual(inventory("complete"), all);
  for (const role of ["main", "v022"].filter(key => binaries[key])) {
    const before = inventory(role);
    assert.ok(before.length >= 100);
    if (role === "main") assert.deepEqual(all, before);
    for (const old of before) {
      const entry = all.find(e => e.externalId === old.externalId);
      assert.ok(entry, old.externalId);
      if (old.kind === "command") {
        for (const arg of old.data.args) {
          assert.deepEqual(entry.data.args.find(a => a.name === arg.name), arg, old.externalId);
        }
        assert.equal(entry.data.mcpTool, old.data.mcpTool);
      } else assert.deepEqual(entry.data.inputSchema, old.data.inputSchema);
    }
  }
  const client = commands.filter(c => c.data.mcpTool || ["mcp", "sql"].includes(c.data.name));
  assert.equal(client.length, 15);
  const subsets = {
    client, packages: commands.filter(c => packages.includes(c.data.name)),
    server: commands.filter(c => [...hosting, "contract guard", "contract check"].includes(c.data.name)),
    local: commands.filter(c => ![...packages, ...hosting].includes(c.data.name)),
  };
  const counts: Record<string, number> = {};
  for (const [role, expected] of Object.entries(subsets)) {
    const entries = inventory(role);
    const got = entries.filter(e => e.kind === "command");
    const names = expected.map(e => e.data.name);
    if (role !== "local") names.push("describe");
    assert.deepEqual(got.map(e => e.data.name).sort(), names.sort(), role);
    for (const entry of expected) {
      const wanted = structuredClone(entry);
      if (role === "client" && entry.data.name === "campaign") {
        wanted.data.args = wanted.data.args.filter(a => !["portal", "skip", "baseline"].includes(a.name));
      }
      assert.deepEqual(got.find(c => c.externalId === entry.externalId), wanted, role);
    }
    const schemas = (list: Entry[]) => list.filter(e => e.kind === "mcp-tool")
      .map(e => [e.externalId, e.data.inputSchema]);
    assert.deepEqual(schemas(entries), role === "server" ? schemas(tools) : []);
    if (role === "server") {
      for (const e of entries.filter(e => e.kind === "mcp-tool")) assert.deepEqual(e.data.cliCommands, []);
    }
    counts[role] = got.length;
  }
  return { commands: commands.length, tools: tools.length, ...counts };
}

const portal = "examples/reference-portal";
function sample(role: string, args: string[]): Sample {
  const { us, output } = invoke(role, args);
  if (args[0] === "--version") {
    assert.match(output, /^seikika \d+\.\d+\.\d+/);
    return { us, result: true };
  }
  if (args.at(-1) === "--help") {
    assert.ok(output.includes("Usage:") && output.includes("--help"));
    return { us, result: true };
  }
  const doc = JSON.parse(output);
  if (args[0] === "report") {
    assert.ok(doc.fixtures && Object.keys(doc.scores).length);
    return { us, result: doc.scores };
  }
  assert.equal(doc.ok, true);
  if (args[0] === "sql") {
    assert.equal(doc.http_reads, 0);
    assert.equal(doc.incomplete, false);
    assert.deepEqual(doc.rows, [{ n: args.includes("--portal") ? 21 : 1 }]);
    return { us, result: doc.rows };
  }
  return { us, result: doc };
}

// Use a real cross-profile handoff. Neither command may silently invoke another CLI.
function packageSmoke(dir: string) {
  execFileSync("git", ["init", "-q", dir]);
  execFileSync("git", ["-C", dir, "remote", "add", "origin", "git@github.com:acme/templates.git"]);
  writeFileSync(join(dir, "template.yaml"), `apiVersion: scaffolder.backstage.io/v1beta3
kind: Template
metadata: {name: Cron job}
spec:
  parameters:
    required: [name]
    properties: {name: {type: string}}
  steps:
    - {id: log, action: 'debug:log', input: {message: hello}}
`);
  const manifest = invoke("packages", ["template", "import", dir]).output;
  assert.match(manifest, /cron-job/);
  writeFileSync(join(dir, "seikika.yaml"), manifest);
  assert.equal(JSON.parse(invoke("local", ["validate", "--format", "json", dir]).output).ok, true);
}

async function hostSmoke(dir: string) {
  const listener = createServer();
  listener.listen(0, "127.0.0.1");
  await once(listener, "listening");
  const addr = listener.address();
  assert.ok(addr && typeof addr === "object");
  const host = "127.0.0.1:" + addr.port;
  listener.close();
  await once(listener, "close");
  const server = spawn(binaries.server, ["serve", portal, "--fixtures", "--listen", host], {
    env: { ...env, SEIKIKA_STATE_DIR: dir, SEIKIKA_TELEMETRY: "local",
      SEIKIKA_CONNECTORS: "off", SEIKIKA_OPENFGA_BIN: "/nonexistent" },
    stdio: ["ignore", "ignore", "inherit"],
  });
  const stopped = once(server, "exit");
  try {
    const url = "http://" + host;
    for (let i = 0; ; i++) {
      assert.ok(i < 150 && server.exitCode === null, "server unavailable");
      const response = await fetch(url + "/readyz", { signal: AbortSignal.timeout(1000) }).catch(() => null);
      if (response?.ok) break;
      await setTimeout(200);
    }
    const home = await fetch(url, { signal: AbortSignal.timeout(5000) });
    assert.ok(home.ok && /<html/i.test(await home.text()));
    const auth = ["--url", url, "--as", "alice"];
    const item = invoke("client", ["get", "repository:payments-api", "-o", "json", ...auth]);
    assert.deepEqual(JSON.parse(item.output).fields.admins, ["alice"]);
    const req = JSON.stringify({ jsonrpc: "2.0", method: "tools/list", id: 42 });
    const response = execFileSync(binaries.client, ["mcp", ...auth],
      { input: req + "\n", env, timeout: 15000, encoding: "utf8" });
    const msg = JSON.parse(response);
    assert.equal(msg.id, 42);
    assert.deepEqual(msg.result.tools.map((t: {name: string}) => t.name).sort(),
      inventory("server").filter(e => e.kind === "mcp-tool").map(e => e.data.name).sort());
  } finally {
    server.kill("SIGKILL");
    await stopped;
  }
}

async function smoke() {
  const version = readFileSync("Cargo.toml", "utf8").match(/^\[workspace\.package\]\s+version\s*=\s*"([^"]+)"/m);
  assert.ok(version, "missing workspace version");
  for (const role of roles) assert.equal(invoke(role, ["--version"]).output.trim(), "seikika " + version[1], role);
  const df = JSON.parse(invoke("complete", ["sql", "--engine", "datafusion", "--budget", "0", "SELECT 1 AS n"]).output);
  assert.equal(df.engine, "datafusion");
  assert.deepEqual(df.rows, [{ n: 1 }]);
  assert.equal(df.ok, true);
  for (const role of ["client", "lite", "local", "standard", "complete"]) {
    const engines = JSON.parse(invoke(role, ["sql", "--engines"]).output);
    assert.deepEqual(engines, { sqlite: true, datafusion: role === "complete", process_protocol: 1,
      portal: !["lite", "client"].includes(role) }, role);
    sample(role, ["sql", "--budget", "0", "SELECT 1 AS n"]);
  }
  for (const [role, ...args] of [
    ["lite", "describe"], ["client", "campaign", "--portal", "."], ["server", "sql", "--engines"],
    ["packages", "serve", "--help"], ["local", "serve", "--help"], ["local", "install", "--help"],
    ["local", "contract", "migrate", "--help"], ["client", "sql", "--portal", portal, "SELECT 1"],
  ]) assert.equal(invoke(role, args, 2).output, "");
  const dir = mkdtempSync(join(tmpdir(), "cli-distributions-"));
  try {
    packageSmoke(join(dir, "templates"));
    const html = invoke("local", ["report", "--fixtures", portal, "-o", "html"]).output;
    assert.ok(/<html/i.test(html) && html.includes("payments-api") && !html.includes("/*REPORT_BODY*/"));
    await hostSmoke(join(dir, "state"));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

// Linux GNU release inputs. Only the selected role is installed.
const prior = { lite: 7526632, standard: 44323472, complete: 71204344 };
// Same tree on ubuntu-latest in #1094, job 164821531750. The paired
// comparison always uses the local reference whose digest we check below.
const hostedPrior = { lite: 7565040, standard: 44379672, complete: 71255168 };
function previousInstall(verify: boolean, hosted: boolean) {
  return verify && hosted ? hostedPrior : prior;
}
function fits(bytes: number, limit: number, ancillary: number, previous: number) {
  return bytes <= limit && bytes + ancillary <= limit + previous;
}
const companions = ["CHANGELOG.md", "LICENSE", "README.md"];
const priorReadmeAndLicense = 30672 + 12068;
const priorChangelog = 116055;
function inspect(root: string, verify: boolean) {
  // Keep all files in the totals. In ongoing CI use the same release
  // notes on both sides so Version Packages can add its changelog entry.
  const notes = verify ? lstatSync("CHANGELOG.md").size : priorChangelog;
  const priorAncillary = priorReadmeAndLicense + notes;
  let ancillary = 0;
  for (const file of companions) {
    const checked = readFileSync(file === "CHANGELOG.md" ? file : join("crates/seikika-cli", file));
    ancillary += checked.length;
    for (const role of roles) {
      const path = join(root, role, file);
      assert.ok(lstatSync(path).isFile());
      assert.ok(readFileSync(path).equals(checked), path);
    }
  }
  const input = Object.fromEntries(Object.entries(binaries).map(([key, path]) => {
    assert.ok(lstatSync(path).isFile());
    const data = readFileSync(path);
    return [key, { bytes: data.length, sha256: createHash("sha256").update(data).digest("hex") }];
  }));
  assert.equal(new Set(Object.values(input).map(r => r.sha256)).size, Object.keys(input).length, "duplicate executable");
  if (!verify) {
    assert.equal(input.v022.sha256, "1bb7fa1dfc283c229d06b7d4bdaf29045d9161bddb0600d9b4b62cfcf6d2ff62");
    assert.equal(input.main.sha256, "8b1ef4de2f8773269e9c2131817797b5dbc83f7b7fb59c2eab08adb09344e385");
    assert.equal(input.main.bytes, prior.standard);
  }
  const total = Object.fromEntries(roles.map(role => [role, input[role].bytes + ancillary]));
  const caps = previousInstall(verify, process.env.GITHUB_ACTIONS === "true");
  for (const role of roles) {
    const max = role === "complete" ? caps.complete : role === "lite" ? caps.lite : caps.standard;
    assert.ok(fits(input[role].bytes, max, ancillary, priorAncillary),
      `${role}: executable ${input[role].bytes}/${max}, installed ${total[role]}/${max + priorAncillary} bytes`);
    if (role !== "complete" && role !== "standard") assert.ok(input[role].bytes < input.standard.bytes);
  }
  return { input, total };
}

function measure(input: ReturnType<typeof inspect>["input"]) {
  const failures: string[] = [];
  const results: Record<string, unknown> = {};
  function trial(name: string, args: string[], variants: string[]) {
    const order = ["main", "v022", ...variants];
    const samples: Record<string, Sample[]> = Object.fromEntries(order.map(r => [r, []]));
    for (const role of order) sample(role, args);
    for (let round = 0; round < 48; round++) {
      for (let j = 0; j < order.length; ++j) {
        const role = order[(round + j) % order.length];
        samples[role].push(sample(role, args));
      }
    }
    for (const role of variants) {
      for (const base of ["main", "v022"]) {
        const limit = role === "complete" ? prior.complete :
          role === "standard" ? input.main.bytes : Math.min(input.standard.bytes, input.main.bytes);
        if (!passes(samples[base], samples[role], input[role].bytes, limit)) {
          failures.push([name, role, base].join("/"));
        }
      }
    }
    results[name] = Object.fromEntries(order.map(key => {
      const us = samples[key].map(s => s.us);
      const sorted = us.toSorted((a, b) => a - b);
      return [key, { median: (sorted[23] + sorted[24]) / 2, p95: sorted[45], us }];
    }));
  }
  const full = ["standard", "complete"];
  const local = ["local", ...full];
  trial("version", ["--version"], roles);
  trial("get", ["get", "--help"], ["client", ...local]);
  trial("serve", ["serve", "--help"], ["server", ...full]);
  trial("import", ["template", "import", "--help"], ["packages", ...full]);
  trial("sql", ["sql", "--budget", "0", "SELECT 1 AS n"], ["lite", "client", ...local]);
  trial("catalog", ["sql", "--portal", portal, "--budget", "0", "SELECT count(*) AS n FROM catalog.entities"], local);
  trial("validate", ["validate", "--format", "json", portal], local);
  trial("report", ["report", "--fixtures", portal, "-o", "json"], local);
  return { input, results, failures };
}

const args = process.argv.slice(2);
if (args.length === 1 && args[0] === "--controls") {
  const decisions = controls();
  console.log(JSON.stringify({ benchmarkSha256: createHash("sha256").update(readFileSync(import.meta.filename)).digest("hex"), ...decisions }, null, 2));
  assert.deepEqual(decisions, { slow: false, missing: false, equal: true, oversized: false, wrong: false });
} else {
  const verify = args[0] === "--verify";
  assert.equal(args.length, verify ? 2 : 3, "Pass --verify DIR or published 0.22.0, main and DIR");
  for (const role of roles) {
    const dir = join(args.at(-1)!, role);
    assert.ok(lstatSync(dir).isDirectory());
    assert.deepEqual(readdirSync(dir).sort(), ["CHANGELOG.md", "LICENSE", "README.md", "seikika"]);
    binaries[role] = join(dir, "seikika");
  }
  if (!verify) [binaries.v022, binaries.main] = args;
  const { input, total } = inspect(args.at(-1)!, verify);
  const dx = contracts();
  await smoke();
  if (verify) console.log(JSON.stringify({ input, total, dx }));
  else {
    const run = measure(input);
    console.log(JSON.stringify({ dx, total, ...run }));
    assert.deepEqual(run.failures, []);
  }
}
