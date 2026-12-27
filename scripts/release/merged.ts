// The review decision comes from GitHub's merged PR metadata for this exact main push.
import { execFileSync } from "node:child_process";
import { appendFileSync, readFileSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
import semver from "semver";
import { cargoVersion } from "./portable.ts";
import { externalPrerequisites } from "./prerequisites.ts";
import type { Candidate } from "./prerequisites.ts";
import { pythonProject, stable } from "./registry.ts";

const repository = "seikika/seikika";
const branch = "changeset-release/version-packages";
const npm = {
  ui: "npm/ui-kit/package.json",
  "astro-report": "npm/report-ui/package.json",
  connector: "extensions/connectors/node/package.json",
};
const command = (program: string, ...args: string[]) =>
  execFileSync(program, args, { encoding: "utf8" }).trim();
const git = (...args: string[]) => command("git", ...args);
const env = process.env;
type PrRef = { ref: string; repo: { full_name: string } | null };
type Pr = {
  merged_at: string | null;
  merge_commit_sha: string;
  base: PrRef;
  head: PrRef;
};
function versions(rev: string) {
  const result: Record<string, string> = {
    portable: cargoVersion(git("show", rev + ":Cargo.toml")),
  };
  for (const [name, path] of Object.entries(npm)) {
    const pkg = JSON.parse(git("show", rev + ":" + path));
    if (pkg.name !== "@seikika/" + name)
      throw Error("unexpected package in " + path);
    result[name] = stable(pkg.version);
  }
  const project = pythonProject(
    git("show", rev + ":extensions/connectors/python/pyproject.toml"),
  );
  if (project.name !== "seikika-connector")
    throw Error("unexpected Python project");
  result[project.name] = project.version;
  return result;
}

function consumed(base: string) {
  const files = git(
    "diff",
    "--diff-filter=D",
    "--no-renames",
    "--name-only",
    "-z",
    base,
    "HEAD",
    "--",
    ".changeset",
  );
  return files
    .split("\0")
    .some(
      (path) =>
        /^\.changeset\/[^./][^/]*\.md$/.test(path) &&
        !/^\.changeset\/README\.md$/i.test(path) &&
        !/^\.changeset\/(?:AGENTS|CLAUDE|GEMINI)\.md$/.test(path),
    );
}

function pushBase(before: string) {
  if (!/^[0-9a-f]{40}$/.test(before))
    throw Error("expected a main push base SHA");
  git("merge-base", "--is-ancestor", before, "HEAD");
  return before;
}

function githubRows<T>(path: string, selector: string): T[] {
  return command("gh", "api", "--paginate", "--jq", selector + " | @json", path)
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line));
}
function mergedPulls(sha: string) {
  return githubRows<Pr>(
    "repos/" + repository + "/commits/" + sha + "/pulls",
    ".[]",
  ).filter((pr) => pr.merged_at && pr.merge_commit_sha === sha);
}
function versionPackages(pr: Pr) {
  return (
    pr.base.ref === "main" &&
    pr.head.ref === branch &&
    pr.base.repo?.full_name === repository &&
    pr.head.repo?.full_name === repository
  );
}

function changedVersions(base: string) {
  const changed = new Map<string, string>();
  const before = versions(base);
  for (const [name, version] of Object.entries(versions("HEAD"))) {
    if (version === before[name]) continue;
    if (!semver.gt(version, before[name]))
      throw Error(
        name + " must advance from " + before[name] + " to " + version,
      );
    changed.set(name, version);
  }
  return changed;
}

async function approvedVersions(base: string, sha: string) {
  if (git("rev-parse", "HEAD") !== sha)
    throw Error("checkout must match the main push SHA");
  if (!consumed(base)) return new Map<string, string>();
  let merged: Pr[] = [];
  for (const ms of [0, 5000, 10000]) {
    await delay(ms);
    merged = mergedPulls(sha);
    if (merged.length) break;
  }
  if (!merged.length)
    throw Error(
      "no merged PR found for the commit that consumed changesets; check the SHA and retry",
    );
  if (!merged.some(versionPackages)) return new Map<string, string>();
  const changed = changedVersions(base);
  if (!changed.size)
    throw Error(
      "Version Packages merge consumed intent without advancing a version",
    );
  return changed;
}

async function waitForCi(sha: string) {
  // A queue of pushes to main has made one CI run take over an hour.
  const deadline = Date.now() + 100 * 60_000;
  while (Date.now() < deadline) {
    const [run] = JSON.parse(
      command(
        "gh",
        "run",
        "list",
        "--repo",
        repository,
        "--workflow",
        "ci.yml",
        "--branch",
        "main",
        "--commit",
        sha,
        "--event",
        "push",
        "--limit",
        "1",
        "--json",
        "status,conclusion,url,updatedAt",
      ),
    );
    if (run?.status === "completed") {
      console.log("Main CI:", run.url, run.conclusion);
      // Let the bounded recovery workflow claim a just-finished main run.
      // Every poll still requires success on this exact SHA.
      if (run.conclusion === "failure" && Date.now() - Date.parse(run.updatedAt) < 180000) {
        await delay(30000);
        continue;
      }
      if (run.conclusion !== "success")
        throw Error("main CI must pass before publication");
      return;
    }
    await delay(30000);
  }
  throw Error("main CI has not completed for " + sha + "; retry this run");
}

// A failed main-push run can lend its immutable build inputs and successful
// image rehearsal only to the same approved, still-current Cargo release.
async function recoverySource(id: string) {
  if (!/^[1-9][0-9]*$/.test(id)) throw Error("expected a workflow run ID");
  const path = "repos/" + repository + "/actions/runs/" + id;
  const run = JSON.parse(command("gh", "api", path));
  const sha = run.head_sha;
  if (
    run.path !== ".github/workflows/publish-crates.yml" ||
    run.event !== "push" ||
    run.head_branch !== "main" ||
    run.head_repository?.full_name !== repository ||
    run.status !== "completed" ||
    run.conclusion !== "failure" ||
    !/^[a-f0-9]{40}$/.test(sha)
  )
    throw Error("expected a failed canonical main-push Rust publication");
  git("merge-base", "--is-ancestor", sha, "HEAD");
  const version = cargoVersion(git("show", sha + ":Cargo.toml"));
  if (version !== cargoVersion(git("show", "HEAD:Cargo.toml")))
    throw Error("a later Cargo release is already on main");
  if (!mergedPulls(sha).some(versionPackages))
    throw Error("recovery requires the exact Version Packages merge");
  const jobs = githubRows<{ name: string; conclusion: string }>(
    path + "/jobs?filter=latest&per_page=100",
    ".jobs[]",
  );
  for (const name of ["gate", "package", "image-rehearsal / image rehearsal"]) {
    if (!jobs.some((job) => job.name === name && job.conclusion === "success"))
      throw Error("original release did not pass " + name);
  }
  await waitForCi(sha);
  return { sha, version };
}

async function main() {
  const lane = process.argv[2];
  const event = JSON.parse(readFileSync(env.GITHUB_EVENT_PATH!, "utf8"));
  if (lane === "portable-preflight") {
    const base =
      env.GITHUB_EVENT_NAME === "push" ? pushBase(event.before) : "HEAD^1";
    console.log(
      consumed(base) && versions("HEAD").portable !== versions(base).portable,
    );
    return;
  }
  if (lane === "npm-preflight") {
    if (!consumed("HEAD^1"))
      throw Error("Version Packages candidate must consume a changeset");
    const changed = changedVersions("HEAD^1");
    const selected = Object.keys(npm).filter((name) => changed.has(name));
    appendFileSync(env.GITHUB_OUTPUT!, "selected=" + selected.join(" ") + "\n");
    return;
  }
  if (lane !== "npm" && lane !== "pypi" && lane !== "portable")
    throw Error("expected npm, npm-preflight, pypi, portable or portable-preflight");
  if (
    env.GITHUB_REPOSITORY !== repository ||
    env.GITHUB_REF !== "refs/heads/main"
  )
    throw Error("release gate requires the canonical repository on main");
  let selected = { npm: Object.keys(npm), pypi: ["seikika-connector"], portable: ["portable"] }[lane];
  let tag = "";
  let approvedSource = "HEAD";
  // A manual Python dispatch builds artifacts. Only an approved main push uploads them.
  let publish = lane !== "pypi" && event.inputs?.publish === "true";
  if (
    env.GITHUB_EVENT_NAME === "workflow_dispatch" &&
    event.inputs?.resume_run
  ) {
    if (lane !== "portable") throw Error("expected the portable release lane");
    const { sha, version } = await recoverySource(event.inputs.resume_run);
    approvedSource = sha;
    appendFileSync(env.GITHUB_OUTPUT!, "sha=" + sha + "\n");
    if (publish) tag = "v" + version;
  } else if (env.GITHUB_EVENT_NAME !== "workflow_dispatch") {
    const sha = env.GITHUB_SHA!;
    if (env.GITHUB_EVENT_NAME !== "push" || event.after !== sha)
      throw Error("expected a main push at the release SHA");
    const changed = await approvedVersions(pushBase(event.before), sha);
    selected = selected.filter((name) => changed.has(name));
    if (selected.includes("portable")) tag = "v" + changed.get("portable");
    publish = selected.length > 0;
    if (publish) await waitForCi(sha);
  }
  const planPath = ".changeset/release-plan.json";
  const reviewedPython = lane === "pypi" && env.GITHUB_EVENT_NAME === "push";
  if (publish && (reviewedPython ||
      (lane === "portable" && git("ls-tree", "--name-only", approvedSource, planPath)))) {
    const candidate: Candidate & { publishers: Record<string, string> } =
      JSON.parse(git("show", approvedSource + ":" + planPath));
    const local = new Set(
      Object.keys(candidate.publishers).filter(
        (name) => candidate.publishers[name] === lane,
      ),
    );
    if (reviewedPython) {
      const [name] = selected;
      const identity = candidate.identities[name];
      if (!candidate.artifacts.includes(name) || !local.has(name) ||
          identity?.kind !== "pypi" || identity.name !== name ||
          identity.version !== versions(approvedSource)[name])
        throw Error("Python project differs from the reviewed release plan");
    }
    await externalPrerequisites(candidate, local, local);
  }
  appendFileSync(
    env.GITHUB_OUTPUT!,
    "selected=" +
      selected.join(" ") +
      "\npublish=" +
      publish +
      "\ntag=" +
      tag +
      "\n",
  );
}
await main();
