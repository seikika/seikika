// Only a job that never acquired a runner can be retried here. The original
// workflow still owns release authorization, verification and tagging.
import { execFileSync } from "node:child_process";
import { pathToFileURL } from "node:url";
import { pages, requiredInstalls } from "./github.mts";

type Run = {
  event: string; head_branch: string; path: string; status: string;
  head_repository: { full_name: string }; conclusion: string; run_attempt: number;
};
type Job = {
  id: number; name: string; conclusion: string; run_attempt: number;
  runner_name: string | null; steps: unknown[];
};

function unassigned(job: Job) {
  return job.conclusion === "cancelled" && Number.isSafeInteger(job.id) &&
    (job.runner_name === null || job.runner_name === "") &&
    Array.isArray(job.steps) && job.steps.length === 0;
}

export function candidate(run: Run, jobs: Job[], history: Job[]) {
  const ci = run.path === ".github/workflows/ci.yml";
  if (run.event !== "push" || run.head_branch !== "main" ||
      run.head_repository?.full_name !== "seikika/seikika" ||
      (!ci && run.path !== ".github/workflows/publish-crates.yml") ||
      run.status !== "completed" || run.conclusion !== "failure" ||
      !Number.isSafeInteger(run.run_attempt) || run.run_attempt < 1) return;
  const single = (name: string) => {
    const found = jobs.filter(job => job.name === name);
    return found.length === 1 ? found[0] : undefined;
  };
  const checks = ci
    ? ["macos-15", "macos-15-intel", "windows-2025"].map(os => "embedded UI (" + os + ")")
    : requiredInstalls(jobs);
  if (ci) {
    // Readiness is downstream of the cancelled check. It must run again too.
    if (single("changes")?.conclusion !== "success" ||
        single("merge-readiness")?.conclusion !== "failure") return;
  } else if (!["gate", "package", "publish", "registry-smoke / version"]
      .every(name => single(name)?.conclusion === "success") ||
      single("release-tag")?.conclusion !== "skipped") return;
  const problem = jobs.filter(j => !["success", "skipped"].includes(j.conclusion) &&
    !(ci && j.name === "merge-readiness"));
  const job = problem[0];
  if (problem.length !== 1 || !unassigned(job) || job.run_attempt !== run.run_attempt ||
      !checks.includes(job.name)) return;
  // Windows integration depends on the entire install matrix.
  const join = "registry-smoke / Smoke (windows-2025, locked)";
  const split = checks.some(name => name.includes("windows-2025-cli"));
  for (const name of checks) {
    if (name === job.name && single(name) === job) continue;
    const expected = split && name === join ? "skipped" : "success";
    if (single(name)?.conclusion !== expected) return;
  }
  // A failed gate can consume a workflow attempt before installs even exist.
  // Count this check's actual history, including manual retries, instead.
  const attempts = history.filter(j => j.name === job.name);
  if (!attempts.some(j => j.id === job.id) || attempts.length > 2 ||
      !attempts.every(unassigned)) return;
  return job.id;
}

export function capacity(messages: string[]) {
  return messages.some(m => m === "The job was not acquired by Runner of type hosted even after multiple attempts");
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const id = process.env.RUN_ID;
  if (!id || !/^\d+$/.test(id)) throw Error("Missing workflow run ID");
  const path = "actions/runs/" + id;
  // The dispatcher is itself the last job of the failed run. Wait for
  // completion before asking GitHub to retry one specific dependent chain.
  let [run] = pages(path);
  for (let poll = 0; run.status !== "completed" && poll < 18; poll++) {
    await new Promise(resolve => setTimeout(resolve, 5000));
    [run] = pages(path);
  }
  if (run.status !== "completed") throw Error("Original run has not settled");
  const latestJobs = pages(path + "/jobs?filter=latest&per_page=20");
  const jobs: Job[] = latestJobs.flatMap(p => p.jobs);
  if (jobs.length !== latestJobs[0].total_count || new Set(jobs.map(j => j.id)).size !== jobs.length)
    throw Error("Incomplete job inventory");
  const all = pages(path + "/jobs?filter=all&per_page=20");
  const history: Job[] = all.flatMap(p => p.jobs);
  if (history.length !== all[0].total_count || new Set(history.map(j => j.id)).size !== history.length)
    throw Error("Incomplete attempt history");
  const retry = candidate(run, jobs, history);
  const target = retry && jobs.find((j: Job) => j.id === retry);
  if (target && history.filter(j => j.name === target.name).every(j =>
    capacity(pages("check-runs/" + j.id + "/annotations").flat().map(a => a.message)))) {
    const [latest] = pages(path);
    if (latest.run_attempt !== run.run_attempt || latest.status !== "completed") throw Error("Run changed");
    console.log("Retrying unassigned job", retry, "from attempt", run.run_attempt);
    execFileSync("gh", ["api", "-X", "POST", "repos/seikika/seikika/actions/jobs/" + retry + "/rerun"]);
  } else console.log("No eligible capacity cancellation. Inspect the original run", id);
}
