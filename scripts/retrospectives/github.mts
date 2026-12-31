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
  created_at?: string;
  display_title?: string;
  head_repository?: { full_name: string };
  html_url: string;
};

export function pages(path: string) {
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
const rustPublication = ".github/workflows/publish-crates.yml";
const npmPublication = ".github/workflows/publish-npm.yml";
const pythonPublication = ".github/workflows/publish-pypi.yml";
const stablePages = ".github/workflows/pages.yml";
const publicationWorkflows = new Set([
  taggedRelease,
  rustPublication,
  npmPublication,
  pythonPublication,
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

// These three v0.9.0 dispatches predate the run names. The release operator
// verified their original source and outcomes in PR #597.
const v090Source = "2d6760b2037a861b8fd427b2dcd3dcdf97d70234";
const historicalLinks: Record<number, string> = {
  48235898421: "Resume Rust publication run 48231066584",
  48245876204: "Resume GitHub Release run 48239741831",
  48247030638: "Stable docs for release run 48245876204 at " + v090Source,
};

export type Job = { name: string; conclusion: string | null; completed_at: string | null;
  steps?: { name: string; conclusion: string | null }[] };
type ObservedRun = {
  workflow: string;
  url: string;
  attempt: number;
  status: string;
  conclusion: string | null;
  updatedAt: string;
  sourceRun?: number;
  verifiedAt?: string;
  installerVerifiedAt?: string;
};
type ObservedRuns = ObservedRun[];
type Lanes = { portable: boolean; npm: boolean; python?: boolean };

export function releaseLanes(paths: string[]): Lanes {
  return {
    portable: paths.includes("Cargo.toml"),
    npm: paths.some(path => ["npm/ui-kit", "npm/report-ui", "extensions/connectors/node"]
      .some(dir => path === dir + "/package.json")),
    python: paths.includes("extensions/connectors/python/pyproject.toml"),
  };
}
type Snapshot = { runs: ObservedRuns; lanes?: Lanes };

function lastSuccessfulCheck(checks: Job[]) {
  if (checks.length && checks.every(job => job.conclusion === "success" && job.completed_at))
    return checks.map(job => job.completed_at!).sort().at(-1);
}

export const platforms = ["ubuntu-24.04", "ubuntu-24.04-arm", "macos-15-intel", "macos-15", "windows-2025"];
const smoke = (os: string) => "registry-smoke / Smoke (" + os + ", locked)";
export const registryChecks = platforms.map(smoke);
const parallel = ["windows-2025-stdio", "windows-2025-scim",
  "macos-15-intel-portal", "macos-15-intel-connectors"].map(smoke);

// A single new job identifies the full layout, even during partial capacity failures.
// Keep the old rosters for release accounts collected before the split.
export function requiredInstalls(jobs: { name: string }[]) {
  const connectors = smoke("windows-2025-connectors");
  const split = ["windows-2025-cli", "windows-2025-tools"].map(smoke);
  if (jobs.some(job => parallel.includes(job.name)))
    return [...registryChecks.filter(name => name !== smoke("macos-15-intel")), ...split, ...parallel];
  if (jobs.some(job => split.includes(job.name))) return [...registryChecks, connectors, ...split];
  return jobs.some(job => job.name === "prepare" || job.name === connectors)
    ? [...registryChecks, connectors] : registryChecks;
}

export const installerChecks = [
  "custom-mise / mise smoke",
  "custom-mise / Consumer actions smoke (ubuntu-latest)",
  "custom-mise / Consumer actions smoke (ubuntu-24.04-arm)",
];

export function exactChecks(jobs: Job[], expected: string[]) {
  const matched = jobs.filter(job => expected.includes(job.name));
  if (matched.length !== expected.length || new Set(matched.map(job => job.name)).size !== expected.length)
    return undefined;
  return lastSuccessfulCheck(matched);
}

export function observation(
  pr: Pull,
  direct: Run[],
  dispatches: Run[] = [],
  jobs: (id: number) => Job[] = () => [],
): ObservedRuns {
  const linked = new Map<number, { run: Run; sourceRun?: number }>();
  for (const run of direct) {
    if (publication(run, pr.merge_commit_sha))
      linked.set(run.id, { run });
  }
  for (const run of [...dispatches].sort((a, b) => a.id - b.id)) {
    if (
      run.event !== "workflow_dispatch" || run.head_branch !== "main" ||
      run.head_repository?.full_name !== repository ||
      !Number.isFinite(Date.parse(run.created_at ?? "")) ||
      Date.parse(run.created_at!) < Date.parse(pr.merged_at!)
    ) continue;
    const title = (pr.merge_commit_sha === v090Source && historicalLinks[run.id]) ||
      run.display_title || "";
    const recovery = /^Resume (Rust publication|GitHub Release) run ([1-9]\d*)$/.exec(title);
    const docs = /^Stable docs for release run ([1-9]\d*) at ([a-f0-9]{40})$/.exec(title);
    const sourceRun = Number(recovery?.[2] ?? docs?.[1]);
    const source = linked.get(sourceRun);
    if (!source || sourceRun >= run.id) continue;
    if (recovery) {
      const workflow = recovery[1] === "Rust publication" ? rustPublication : taggedRelease;
      if (run.path !== workflow || source.run.path !== workflow ||
          source.sourceRun !== undefined || source.run.conclusion !== "failure")
        continue;
    } else if (!docs || run.path !== stablePages || source.run.path !== taggedRelease ||
        docs[2] !== pr.merge_commit_sha) {
      continue;
    }
    linked.set(run.id, { run, sourceRun });
  }
  return [...linked.values()]
    .sort((a, b) => a.run.id - b.run.id)
    .map(({ run, sourceRun }) => {
      const observation: ObservedRun = {
        workflow: run.path,
        url: run.html_url,
        attempt: run.run_attempt,
        status: run.status,
        conclusion: run.conclusion,
        updatedAt: run.updated_at,
      };
      if (sourceRun !== undefined) observation.sourceRun = sourceRun;
      if (
        ["in_progress", "completed"].includes(run.status) &&
        [rustPublication, taggedRelease, stablePages, npmPublication, pythonPublication].includes(run.path)
      ) {
        const details = jobs(run.id);
        if (run.path === rustPublication) {
          const verified = exactChecks(details, [...requiredInstalls(details), "release-tag"]);
          if (verified) observation.verifiedAt = verified;
        } else if (run.path === taggedRelease) {
          const installed = exactChecks(details, installerChecks);
          if (installed) observation.installerVerifiedAt = installed;
          const image = exactChecks(details, ["custom-image / image"]);
          if (installed && image) observation.verifiedAt = installed > image ? installed : image;
        } else if (run.path === stablePages) {
          // Historical releases had only "deploy". The new publisher has a
          // distinct name so an absent or queued verifier cannot count as delivery.
          const checks = details.some(job => ["publish-pages", "verify-guides"].includes(job.name))
            ? ["publish-pages", "verify-guides"] : ["deploy"];
          const verified = exactChecks(details, checks);
          if (verified) observation.verifiedAt = verified;
        } else {
          const name = run.path === pythonPublication ? "registry-smoke" : "registry-smoke / smoke";
          const smoke = details.filter(job => job.name === name);
          const verified = smoke.length === 1 ? lastSuccessfulCheck(smoke) : undefined;
          if (verified) observation.verifiedAt = verified;
        }
      }
      return observation;
    });
}

export function deliveryEvidence(pr: Pull, { runs, lanes }: Snapshot) {
  const merged = Date.parse(pr.merged_at!);
  const opened = Date.parse(pr.created_at);
  if (
    !Array.isArray(runs) ||
    !Number.isFinite(merged) ||
    !Number.isFinite(opened) ||
    merged < opened
  )
    throw Error("Invalid release evidence for #" + pr.number);
  const urls = new Map<string, ObservedRun>();
  for (const run of runs) {
    const source = run?.sourceRun === undefined ? undefined : urls.get(runPrefix + run.sourceRun);
    const correctSource = run?.workflow === stablePages
      ? source?.workflow === taggedRelease
      : source && [rustPublication, taggedRelease].includes(run.workflow) &&
        source.workflow === run.workflow && source.sourceRun === undefined && source.conclusion === "failure";
    if (
      !run ||
      (!publicationWorkflows.has(run.workflow) && run.workflow !== stablePages) ||
      (run.workflow === stablePages && run.sourceRun === undefined) ||
      (run.sourceRun !== undefined &&
        (!Number.isSafeInteger(run.sourceRun) || !correctSource)) ||
      (run.installerVerifiedAt !== undefined && run.workflow !== taggedRelease) ||
      [run.verifiedAt, run.installerVerifiedAt].some(at => at !== undefined && (
        !["in_progress", "completed"].includes(run.status) ||
        !Number.isFinite(Date.parse(at)) ||
        Date.parse(at) < merged ||
        (run.status === "completed" && Date.parse(at) > Date.parse(run.updatedAt))
      )) ||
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
    urls.set(run.url, run);
  }
  const finishedAt = (observed: ObservedRuns) =>
    observed.length && observed.every(run => run.status === "completed")
      ? observed.map(run => run.updatedAt).sort().at(-1)!
      : null;
  const last = finishedAt(runs.filter(run => run.workflow !== stablePages));
  const milestone = (workflow: string, accept: (run: ObservedRun) => boolean = () => true) => {
    const at = runs.filter(run => run.workflow === workflow && accept(run))
      .flatMap(run => run.verifiedAt ? [run.verifiedAt] : []).sort()[0];
    return at ? minutes(pr.merged_at!, at) : null;
  };
  if (lanes !== undefined &&
      (typeof lanes.portable !== "boolean" || typeof lanes.npm !== "boolean" ||
      (lanes.python !== undefined && typeof lanes.python !== "boolean") ||
      (!lanes.portable && !lanes.npm && !lanes.python)))
    throw Error("Invalid release lanes for #" + pr.number);
  return {
    candidateMinutes: minutes(pr.created_at, pr.merged_at!),
    observedPublicationMinutes: last ? minutes(pr.merged_at!, last) : null,
    observedFinish: finishedAt(runs),
    reruns: runs.reduce((sum, run) => sum + run.attempt - 1, 0),
    runs,
    ...(lanes && {
      lanes,
      distributionMinutes: lanes.portable ? milestone(taggedRelease) :
        lanes.npm ? milestone(npmPublication) : milestone(pythonPublication),
      ...(lanes.python && { pythonMinutes: milestone(pythonPublication) }),
      ...(lanes.portable && lanes.npm && { npmMinutes: milestone(npmPublication) }),
      ...(lanes.portable && { docsMinutes: milestone(stablePages, run =>
        runs.some(source => source.workflow === taggedRelease && source.installerVerifiedAt &&
          source.url === runPrefix + run.sourceRun && run.verifiedAt! >= source.installerVerifiedAt)) }),
    }),
  };
}

export function collect(
  pulls: Pull[],
  observe: (pr: Pull) => ObservedRuns | Snapshot,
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
    let evidence: Snapshot;
    if (existsSync(snapshot)) {
      const frozen = JSON.parse(readFileSync(snapshot, "utf8"));
      if (frozen.revision !== pr.merge_commit_sha)
        throw Error("Archive revision mismatch: " + snapshot);
      evidence = frozen;
    } else {
      const live = observe(pr);
      evidence = Array.isArray(live) ? { runs: live } : live;
    }
    const delivery = deliveryEvidence(pr, evidence);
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
  return records;
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(process.argv[1]).href
) {
  const pulls = pages(
    "pulls?state=closed&base=main&head=seikika:" + branch + "&per_page=100",
  ).flat();
  const active = pulls.filter((pr: Pull) =>
    enrolled(pr) && !existsSync(join(portal, "archive", pr.number + ".json")));
  const earliest = active.map((pr: Pull) => pr.merged_at!).sort()[0];
  const dispatches = recoveryRuns(earliest);
  collect(pulls, pr => live(pr, dispatches));
}

function recoveryRuns(earliest?: string): Run[] {
  return earliest ? [rustPublication, taggedRelease, stablePages]
    .flatMap(workflow => workflowRuns(
      "actions/workflows/" + workflow.split("/").at(-1) +
      "/runs?branch=main&event=workflow_dispatch&created=" + encodeURIComponent(">=" + earliest),
    )) : [];
}

export function live(pr: Pull, dispatches = recoveryRuns(pr.merged_at ?? undefined),
                     observeJobs: (id: number, jobs: Job[]) => void = () => {}) {
  if (!enrolled(pr)) throw Error("Not an authorized release");
  const files = pages("pulls/" + pr.number + "/files?per_page=100").flat();
  if (files.length >= 3000) throw Error("Possibly truncated release diff: " + pr.number);
  const lanes = releaseLanes(files.map(file => file.filename));
  const runs = observation(pr, workflowRuns("actions/runs?head_sha=" + pr.merge_commit_sha),
    dispatches, id => {
      const jobs = pages("actions/runs/" + id + "/jobs?filter=latest&per_page=100").flatMap(page => page.jobs);
      observeJobs(id, jobs);
      return jobs;
    });
  return { runs, lanes };
}

function workflowRuns(path: string): Run[] {
  const results = pages(path + "&per_page=100");
  const runs = results.flatMap((page: { workflow_runs: Run[] }) => page.workflow_runs);
  if (new Set(runs.map(run => run.id)).size !== results[0].total_count ||
      runs.length !== results[0].total_count)
    throw Error("Incomplete publication run inventory for " + path);
  return runs;
}
