// Advisory stage timings only. Release authorization and end-to-end goals stay in status.mts.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

const old = "91ad181f0a847baeb6ec784888813cc10165a50f";
const common = ["ubuntu-24.04", "ubuntu-24.04-arm", "macos-15", "windows-2025-cli",
  "windows-2025-tools", "windows-2025"];
const split = ["macos-15-intel-portal", "macos-15-intel-connectors", "windows-2025-stdio", "windows-2025-scim"];
const smoke = (runner: string) => "registry-smoke / Smoke (" + runner + ", locked)";
function platform(name: string) {
  if (name.startsWith("acceptance")) return "ubuntu-latest";
  const os = name.slice("registry-smoke / Smoke (".length).split(",")[0];
  if (os.startsWith("windows-2025-")) return "windows-2025";
  if (os.startsWith("macos-15-intel-")) return "macos-15-intel";
  return os;
}
type Job = {
  labels: string[];
  name: string; run_id: number; run_attempt: number; head_sha: string; head_branch: string;
  workflow_name: string; conclusion: string; created_at: string; started_at: string; completed_at: string;
};
type Page = { total_count: number; jobs: Job[] };

function stage(page: Page, sha: string, workflow: string, expected: string[], prefix: string) {
  const rows = page.jobs.filter(row => row.name.startsWith(prefix));
  const id = rows[0]?.run_id;
  if (!Number.isSafeInteger(id) || page.total_count !== page.jobs.length ||
      page.jobs.some(j => j.workflow_name !== workflow || j.run_id !== id || j.head_branch !== "main" ||
        j.head_sha !== sha || j.run_attempt !== 1) ||
      rows.length !== expected.length || !expected.every(name => rows.some(j => j.name === name)))
    throw Error("Incomplete or unexpected job set for " + workflow);
  let first = Infinity, last = 0, runner = 0, queue = 0;
  for (const row of rows) {
    const [created, start, end] = [row.created_at, row.started_at, row.completed_at].map(Date.parse);
    if (!row.labels.includes(platform(row.name)) || row.conclusion !== "success" ||
        !(created <= start && start < end)) throw Error("Ineligible job " + row.name);
    first = Math.min(first, created);
    last = Math.max(last, end);
    runner += end - start;
    queue += start - created;
  }
  return { id, elapsed: (last - first) / 1000, runner: runner / 1000, queue: queue / 1000 };
}

function measure(sha: string, ci: Page, crates: Page) {
  if (!/^[0-9a-f]{40}$/.test(sha)) throw Error("Supply the exact release merge SHA");
  const baseline = sha === old;
  const suites = baseline ? ["acceptance"] : ["acceptance", "acceptance-examples"];
  const installs = common.concat(baseline ? ["macos-15-intel", "windows-2025-connectors"] : split);
  const acceptance = stage(ci, sha, "ci", suites, "acceptance");
  const registry = stage(crates, sha, "Publish Rust crates", installs.map(smoke), "registry-smoke / Smoke (");
  if (acceptance.id === registry.id) throw Error("Expected separate workflow runs");
  const runner = acceptance.runner + registry.runner;
  return { sha, acceptance, registry, runner,
    met: acceptance.elapsed <= 1200 && registry.elapsed <= 900 && runner <= 8087 };
}

function controls() {
  const sha = "a".repeat(40);
  const fixture = (names: string[], id: number, workflow_name: string) => ({
    total_count: names.length, jobs: names.map(name => ({
      name, labels: [platform(name)], run_id: id, workflow_name, run_attempt: 1, head_sha: sha, head_branch: "main",
      conclusion: "success", created_at: "2026-01-01T00:00:00Z", started_at: "2026-01-01T00:00:01Z",
      completed_at: "2026-01-01T00:10:00Z",
    })),
  });
  function grade(change?: (ci: Job[], crates: Job[]) => void) {
    const ci = fixture(["acceptance", "acceptance-examples"], 1, "ci");
    const crates = fixture([...common, ...split].map(smoke), 2, "Publish Rust crates");
    change?.(ci.jobs, crates.jobs);
    ci.total_count = ci.jobs.length;
    crates.total_count = crates.jobs.length;
    try { return measure(sha, ci, crates).met; }
    catch (error) {
      if (error instanceof Error && /^(Incomplete|Ineligible)/.test(error.message)) return false;
      throw error;
    }
  }
  return {
    benchmarkSha256: createHash("sha256").update(readFileSync(import.meta.filename)).digest("hex"),
    slow: grade(ci => { ci[1].completed_at = "2026-01-01T00:20:01Z"; }),
    queued: grade((_, rows) => { rows[0].started_at = "2026-01-01T00:15:00Z"; rows[0].completed_at = "2026-01-01T00:15:01Z"; }),
    costly: grade((_, rows) => { for (const row of rows) row.completed_at = "2026-01-01T00:14:00Z"; }),
    missing: grade((_, rows) => { rows.pop(); }),
    skipped: grade(ci => { ci[1].conclusion = "skipped"; }),
    duplicate: grade((_, rows) => { rows[0] = rows[1]; }),
    unrelated: grade((_, rows) => { rows[0].head_sha = old; }),
    wrongHost: grade((_, rows) => { rows[5].labels = ["ubuntu-24.04"]; }),
    mixed: grade(ci => { ci.push({ ...ci[0], name: "changes", run_id: 3 }); }),
    complete: grade(),
  };
}

const [sha, ci, crates] = process.argv.slice(2);
const read = (file: string): Page => JSON.parse(readFileSync(file, "utf8"));
console.log(JSON.stringify(sha === "--controls" ? controls() : measure(sha, read(ci), read(crates)), null, 2));
