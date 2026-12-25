// Release dispatch starts the Pages build early. Only live GitHub jobs from
// the linked release can open the Stable inventory step. No artifact is an approval.
import { setTimeout as sleep } from "node:timers/promises";
import { pathToFileURL } from "node:url";
import { exactChecks, installerChecks, pages } from "./github.mts";
import type { Job } from "./github.mts";

const repo = "seikika/seikika";

export async function waitForInstallers(id = "", sha = "", read = pages, pause = () => sleep(30000)) {
  if (!/^[1-9]\d*$/.test(id) || !/^[a-f0-9]{40}$/.test(sha))
    throw Error("Expected the release run ID and full revision");
  const source = (number: string) => {
    const [run] = read("actions/runs/" + number);
    if (String(run.id) !== number || run.path !== ".github/workflows/release.yml" ||
        run.head_repository?.full_name !== repo || run.repository?.full_name !== repo)
      throw Error("Unexpected release workflow or repository");
    return run;
  };
  const run = source(id);
  const resume = run.event === "workflow_dispatch" && run.head_branch === "main"
    ? /^Resume GitHub Release run ([1-9]\d*)$/.exec(run.display_title)?.[1] : undefined;
  const tag = resume ? source(resume) : run;
  if (tag.head_sha !== sha || !/^v\d+\.\d+\.\d+$/.test(tag.head_branch) ||
      !["push", "workflow_dispatch"].includes(tag.event) ||
      (resume && (tag.conclusion !== "failure" || tag.id >= run.id)))
    throw Error("Expected the tagged release of the requested revision");

  const required = resume ? [...installerChecks, "recover-host"] : installerChecks;
  for (let poll = 0; poll <= 30; poll++) {
    const result = read("actions/runs/" + id + "/jobs?filter=latest&per_page=20");
    const jobs: Job[] = result.flatMap(page => page.jobs);
    if (jobs.length !== result[0].total_count)
      throw Error("Incomplete release job inventory");
    const current = source(id);
    if (current.run_attempt !== run.run_attempt || (current.conclusion && current.conclusion !== "success"))
      throw Error("Release failed or changed attempt. Check the release before retrying Pages.");
    const checked = jobs.filter(job => required.includes(job.name));
    if (new Set(checked.map(job => job.name)).size !== checked.length ||
        checked.some(job => job.conclusion && job.conclusion !== "success"))
      throw Error("Ambiguous or unsuccessful installer checks");
    const verified = exactChecks(jobs, required);
    if (verified) {
      console.log("Verified installer and both consumer jobs for", sha, "in run", id, "at", verified);
      return;
    }
    if (current.status === "completed" || poll === 30) break;
    await pause();
  }
  throw Error("Missing verified installer checks. Inspect the linked release before retrying Pages.");
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href)
  await waitForInstallers(process.env.RELEASE_RUN, process.env.RELEASE_SHA);
