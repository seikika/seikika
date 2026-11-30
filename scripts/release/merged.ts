// The review decision comes from GitHub's merged PR metadata for this exact main push.
import { execFileSync } from "node:child_process";
import { appendFileSync, readFileSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
import semver from "semver";
import { cargoVersion } from "./portable.ts";
import { stable } from "./registry.ts";

const repository = "seikika/seikika";
const branch = "changeset-release/version-packages";
const npm = {
  ui: "npm/ui-kit/package.json",
  "astro-report": "npm/report-ui/package.json",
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

async function approvedVersions(base: string, sha: string) {
  if (git("rev-parse", "HEAD") !== sha)
    throw Error("checkout must match the main push SHA");
  const changed = new Map<string, string>();
  if (!consumed(base)) return changed;
  let merged: Pr[] = [];
  for (const ms of [0, 5000, 10000]) {
    await delay(ms);
    const response = command(
      "gh",
      "api",
      "--paginate",
      "--jq",
      ".[] | @json",
      "repos/" + repository + "/commits/" + sha + "/pulls",
    );
    merged = response
      .split("\n")
      .filter(Boolean)
      .map((s) => JSON.parse(s))
      .filter((pr) => pr.merged_at && pr.merge_commit_sha === sha);
    if (merged.length) break;
  }
  if (!merged.length)
    throw Error(
      "no merged PR found for the commit that consumed changesets; check the SHA and retry",
    );
  if (
    !merged.some(
      (pr) =>
        pr.base.ref === "main" &&
        pr.head.ref === branch &&
        pr.base.repo?.full_name === repository &&
        pr.head.repo?.full_name === repository,
    )
  )
    return changed;
  const before = versions(base);
  for (const [name, version] of Object.entries(versions("HEAD"))) {
    if (version === before[name]) continue;
    if (!semver.gt(version, before[name]))
      throw Error(
        name + " must advance from " + before[name] + " to " + version,
      );
    changed.set(name, version);
  }
  if (!changed.size)
    throw Error(
      "Version Packages merge consumed intent without advancing a version",
    );
  return changed;
}

async function waitForCi(sha: string) {
  const deadline = Date.now() + 3600000;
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
        "status,conclusion,url",
      ),
    );
    if (run?.status === "completed") {
      console.log("Main CI:", run.url, run.conclusion);
      if (run.conclusion !== "success")
        throw Error("main CI must pass before publication");
      return;
    }
    await delay(30000);
  }
  throw Error("main CI has not completed for " + sha + "; retry this run");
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
  if (lane !== "npm" && lane !== "portable")
    throw Error("expected npm, portable or portable-preflight");
  if (
    env.GITHUB_REPOSITORY !== repository ||
    env.GITHUB_REF !== "refs/heads/main"
  )
    throw Error("release gate requires the canonical repository on main");
  let selected = lane === "npm" ? Object.keys(npm) : ["portable"];
  let tag = "";
  let publish = event.inputs?.publish === "true";
  if (env.GITHUB_EVENT_NAME !== "workflow_dispatch") {
    const sha = env.GITHUB_SHA!;
    if (env.GITHUB_EVENT_NAME !== "push" || event.after !== sha)
      throw Error("expected a main push at the release SHA");
    const changed = await approvedVersions(pushBase(event.before), sha);
    selected = selected.filter((name) => changed.has(name));
    if (selected.includes("portable")) tag = "v" + changed.get("portable");
    publish = selected.length > 0;
    if (publish) await waitForCi(sha);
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
