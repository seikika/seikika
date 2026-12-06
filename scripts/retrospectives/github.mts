// Seikika's release authorization is the merge of a same-repository Version Packages PR.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

export const portal = ".seikika/release-retrospectives";
const branch = "changeset-release/version-packages";
const repository = "seikika/seikika";
const first = 271;
type Ref = { ref: string; repo: { full_name: string } | null };
type Pull = {
  number: number;
  base: Ref;
  head: Ref;
  merged_at: string | null;
  merge_commit_sha: string;
  created_at: string;
  html_url: string;
};
type Run = {
  id: number;
  path: string;
  head_sha: string;
  head_branch: string;
  event: string;
  run_attempt: number;
  status: string;
  conclusion: string | null;
  updated_at: string;
  html_url: string;
};

function pages(path: string) {
  return execFileSync(
    "gh",
    ["api", "--paginate", "--jq", "@json", "repos/" + repository + "/" + path],
    { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
  )
    .trim()
    .split("\n")
    .map((line) => JSON.parse(line));
}

export function enrolled(pr: Pull) {
  return (
    pr.number >= first &&
    pr.merged_at &&
    pr.base.ref === "main" &&
    pr.head.ref === branch &&
    pr.base.repo?.full_name === repository &&
    pr.head.repo?.full_name === repository
  );
}

export function dueDate(timestamp: string) {
  const day = new Date(timestamp);
  for (let weekdays = 0; weekdays < 2;) {
    day.setUTCDate(day.getUTCDate() + 1);
    if (![0, 6].includes(day.getUTCDay())) weekdays++;
  }
  return day.toISOString().slice(0, 10);
}

const taggedRelease = ".github/workflows/release.yml";
const publicationWorkflows = new Set([
  taggedRelease,
  ".github/workflows/publish-crates.yml",
  ".github/workflows/publish-npm.yml",
]);
const runPrefix = "https://github.com/" + repository + "/actions/runs/";

function publication(run: Run, sha: string) {
  if (run.head_sha !== sha || !publicationWorkflows.has(run.path)) return false;
  if (run.path === taggedRelease)
    return (
      /^v\d+\.\d+\.\d+$/.test(run.head_branch) &&
      ["push", "workflow_dispatch"].includes(run.event)
    );
  return run.event === "push" && run.head_branch === "main";
}

const minutes = (start: string, end: string) =>
  Math.round((Date.parse(end) - Date.parse(start)) / 60000);

export function observation(pr: Pull, runs: Run[]) {
  return runs
    .filter((run) => publication(run, pr.merge_commit_sha))
    .sort((a, b) => a.id - b.id)
    .map((run) => ({
      workflow: run.path,
      url: run.html_url,
      attempt: run.run_attempt,
      status: run.status,
      conclusion: run.conclusion,
      updatedAt: run.updated_at,
    }));
}

type ObservedRuns = ReturnType<typeof observation>;
function deliveryEvidence(pr: Pull, runs: ObservedRuns) {
  const merged = Date.parse(pr.merged_at!);
  const opened = Date.parse(pr.created_at);
  if (
    !Array.isArray(runs) ||
    !Number.isFinite(merged) ||
    !Number.isFinite(opened) ||
    merged < opened
  )
    throw Error("Invalid release evidence for #" + pr.number);
  const urls = new Set<string>();
  for (const run of runs) {
    if (
      !run ||
      !publicationWorkflows.has(run.workflow) ||
      typeof run.url !== "string" ||
      !run.url.startsWith(runPrefix) ||
      !/^[1-9][0-9]*$/.test(run.url.slice(runPrefix.length)) ||
      !Number.isSafeInteger(run.attempt) ||
      run.attempt < 1 ||
      typeof run.status !== "string" ||
      !run.status ||
      (run.status === "completed"
        ? typeof run.conclusion !== "string" || !run.conclusion
        : run.conclusion !== null) ||
      !Number.isFinite(Date.parse(run.updatedAt)) ||
      Date.parse(run.updatedAt) < merged ||
      urls.has(run.url)
    )
      throw Error("Invalid publication run for #" + pr.number);
    urls.add(run.url);
  }
  const finished =
    runs.length > 0 && runs.every((run) => run.status === "completed");
  const last = finished
    ? runs.reduce((a, b) =>
        Date.parse(a.updatedAt) > Date.parse(b.updatedAt) ? a : b,
      ).updatedAt
    : null;
  return {
    candidateMinutes: minutes(pr.created_at, pr.merged_at!),
    observedPublicationMinutes: last ? minutes(pr.merged_at!, last) : null,
    observedFinish: last,
    reruns: runs.reduce((sum, run) => sum + run.attempt - 1, 0),
    runs,
  };
}

export function collect(
  pulls: Pull[],
  observe: (pr: Pull) => ObservedRuns,
  dir: string = portal,
) {
  const cohort = pulls.filter(enrolled).sort((a, b) => a.number - b.number);
  if (!cohort.some((pr) => pr.number === first))
    throw Error("Release inventory lost pilot anchor #271");
  const ids = cohort.map((pr) => pr.number);
  if (new Set(ids).size !== ids.length)
    throw Error("Duplicate release in GitHub inventory");
  const archive = join(dir, "archive");
  for (const file of existsSync(archive) ? readdirSync(archive) : []) {
    if (!ids.some((id) => file === id + ".json"))
      throw Error("Archived release missing from inventory: " + file);
  }
  const records = cohort.map((pr) => {
    const snapshot = join(archive, pr.number + ".json");
    let runs: ObservedRuns;
    if (existsSync(snapshot)) {
      const frozen = JSON.parse(readFileSync(snapshot, "utf8"));
      if (frozen.revision !== pr.merge_commit_sha)
        throw Error("Archive revision mismatch: " + snapshot);
      runs = frozen.runs;
    } else {
      runs = observe(pr);
    }
    const delivery = deliveryEvidence(pr, runs);
    const id = repository + "/" + pr.number;
    const data = {
      id,
      title: "Version Packages #" + pr.number,
      owner: "group:maintainers",
      source: pr.html_url,
      revision: pr.merge_commit_sha,
      openedAt: pr.created_at,
      mergedAt: pr.merged_at!,
      dueDate: dueDate(delivery.observedFinish ?? pr.merged_at!),
      delivery,
    };
    const hash = createHash("sha256")
      .update(JSON.stringify(data))
      .digest("hex")
      .slice(0, 12);
    return {
      type: "record",
      kind: "attempt",
      externalId: "release:" + id,
      data: { ...data, hash },
    };
  });
  // Build the roster from authorization events, independently of observations and assessment files.
  const subjects = cohort.map(
    (pr) => "release:" + repository + "/" + pr.number,
  );
  writeFileSync(
    join(dir, "attempts.ndjson"),
    records.map((row) => JSON.stringify(row)).join("\n") + "\n",
  );
  writeFileSync(join(dir, "roster.json"), JSON.stringify({ subjects }) + "\n");
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(process.argv[1]).href
) {
  const pulls = pages(
    "pulls?state=closed&base=main&head=seikika:" + branch + "&per_page=100",
  ).flat();
  collect(pulls, (pr) => {
    const results = pages(
      "actions/runs?head_sha=" + pr.merge_commit_sha + "&per_page=100",
    );
    const runs = results.flatMap(
      (page: { workflow_runs: Run[] }) => page.workflow_runs,
    );
    if (
      new Set(runs.map((run: Run) => run.id)).size !== results[0].total_count ||
      runs.length !== results[0].total_count
    )
      throw Error("Incomplete publication run inventory for #" + pr.number);
    return observation(pr, runs);
  });
}
