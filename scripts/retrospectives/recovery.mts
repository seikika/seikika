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

export function candidate(run: Run, jobs: Job[]) {
  if (run.event !== "push" || run.head_branch !== "main" ||
      run.head_repository?.full_name !== "seikika/seikika" ||
      run.path !== ".github/workflows/publish-crates.yml" ||
      run.status !== "completed" || run.conclusion !== "failure" ||
      ![1, 2].includes(run.run_attempt)) return;
  const single = (name: string) => {
    const found = jobs.filter(job => job.name === name);
    return found.length === 1 ? found[0] : undefined;
  };
  if (!["gate", "package", "publish", "registry-smoke / version"]
      .every(name => single(name)?.conclusion === "success") ||
      single("release-tag")?.conclusion !== "skipped") return;
  const registryChecks = requiredInstalls(jobs);
  const problem = jobs.filter(j => !["success", "skipped"].includes(j.conclusion));
  const job = problem[0];
  if (problem.length !== 1 || job.conclusion !== "cancelled" ||
      job.run_attempt !== run.run_attempt || !(job.runner_name === null || job.runner_name === "") ||
      job.steps?.length !== 0 || !Number.isSafeInteger(job.id) ||
      !registryChecks.includes(job.name) || !registryChecks.every(name =>
        name === job.name ? single(name) === job : single(name)?.conclusion === "success")) return;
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
  const jobs = pages(path + "/jobs?filter=latest&per_page=100").flatMap(p => p.jobs);
  const retry = candidate(run, jobs);
  if (retry && capacity(pages("check-runs/" + retry + "/annotations").flat().map(a => a.message))) {
    const [latest] = pages(path);
    if (latest.run_attempt !== run.run_attempt || latest.status !== "completed") throw Error("Run changed");
    console.log("Retrying unassigned registry smoke job", retry, "from attempt", run.run_attempt);
    execFileSync("gh", ["api", "-X", "POST", "repos/seikika/seikika/actions/jobs/" + retry + "/rerun"]);
  } else console.log("No eligible capacity cancellation. Inspect the original run", id);
}
