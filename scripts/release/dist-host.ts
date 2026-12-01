// Recover cargo-dist's host step without rebuilding or replacing a released asset.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  appendFileSync,
  readFileSync,
  readdirSync,
  lstatSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";

const repo = "seikika/seikika";
const command = (program: string, ...args: string[]) =>
  execFileSync(program, args, {
    encoding: "utf8",
    maxBuffer: 32 * 1024 * 1024,
  }).trim();
const gh = (...args: string[]) => command("gh", ...args);
const api = (path: string) =>
  JSON.parse(gh("api", "repos/" + repo + "/" + path));
function rows<T>(path: string, query: string): T[] {
  return gh(
    "api",
    "--paginate",
    "repos/" + repo + "/" + path,
    "--jq",
    query + " | @json",
  )
    .split("\n")
    .filter(Boolean)
    .map((s) => JSON.parse(s));
}
function checkedTag(tag: string, sha: string) {
  if (!/^v\d+\.\d+\.\d+$/.test(tag) || !/^[0-9a-f]{40}$/.test(sha))
    throw Error("expected a stable version tag and immutable commit SHA");
  const ref = api("git/ref/tags/" + tag).object;
  if (ref.type !== "commit" || ref.sha !== sha)
    throw Error("release tag changed");
}

export function validateProducer(
  run: {
    path: string;
    event: string;
    head_branch: string;
    head_sha: string;
    head_repository: { full_name: string };
    conclusion: string;
  },
  jobs: {
    name: string;
    conclusion: string;
    steps: { name: string; conclusion: string }[];
  }[],
) {
  if (
    run.path !== ".github/workflows/release.yml" ||
    !["push", "workflow_dispatch"].includes(run.event) ||
    run.head_repository.full_name !== repo ||
    run.conclusion !== "failure" ||
    !/^v\d+\.\d+\.\d+$/.test(run.head_branch) ||
    !/^[0-9a-f]{40}$/.test(run.head_sha)
  )
    throw Error(
      "expected a failed tagged cargo-dist run in the canonical repository",
    );
  const builds = jobs.filter((j) =>
    j.name.startsWith("build-local-artifacts ("),
  );
  if (
    !builds.length ||
    !builds.every((j) => j.conclusion === "success") ||
    !["plan", "build-global-artifacts"].every((name) =>
      jobs.some((j) => j.name === name && j.conclusion === "success"),
    ) ||
    !jobs.some(
      (j) =>
        j.name === "host" &&
        j.conclusion === "failure" &&
        j.steps.some(
          (s) =>
            s.name === "Create GitHub Release" && s.conclusion === "failure",
        ),
    )
  )
    throw Error(
      "release did not finish building its artifacts before failing at GitHub Release creation",
    );
}

type Manifest = {
  announcement_tag: string;
  announcement_is_prerelease: boolean;
  announcement_title: string;
  announcement_github_body: string;
  releases: { app_version: string }[];
  artifacts: Record<
    string,
    { checksum?: string; checksums?: { sha256?: string } }
  >;
};
const hash = (file: string) =>
  createHash("sha256").update(readFileSync(file)).digest("hex");
export function inspectArtifacts(dir: string, tag: string) {
  const m: Manifest = JSON.parse(
    readFileSync(join(dir, "dist-manifest.json"), "utf8"),
  );
  if (
    m.announcement_tag !== tag ||
    m.announcement_is_prerelease !== false ||
    !m.announcement_title ||
    !m.announcement_github_body ||
    !m.releases.length ||
    !m.releases.every((r) => "v" + r.app_version === tag)
  )
    throw Error("manifest does not describe the approved stable release");
  const files = readdirSync(dir)
    .filter((n) => !n.endsWith("-dist-manifest.json"))
    .sort();
  const expected = [...Object.keys(m.artifacts), "dist-manifest.json"].sort();
  if (files.length < 2 || JSON.stringify(files) !== JSON.stringify(expected))
    throw Error("artifact inventory differs from manifest");
  const hashes = new Map<string, string>();
  for (const n of files) {
    if (
      !/^[a-zA-Z0-9][a-zA-Z0-9._-]*$/.test(n) ||
      !lstatSync(join(dir, n)).isFile()
    )
      throw Error("invalid asset: " + n);
    hashes.set(n, hash(join(dir, n)));
  }
  for (const [name, a] of Object.entries(m.artifacts)) {
    if (a.checksums?.sha256 && a.checksums.sha256 !== hashes.get(name))
      throw Error("manifest digest differs: " + name);
    if (
      a.checksum &&
      (!hashes.has(a.checksum) ||
        readFileSync(join(dir, a.checksum), "utf8").trim().split(/\s+/)[0] !==
          hashes.get(name))
    )
      throw Error("checksum file differs: " + name);
  }
  return { m, hashes };
}
type Asset = { name: string; digest: string; state: string };
export function missing(hashes: Map<string, string>, remote: Asset[]) {
  const pending = new Set(hashes.keys());
  for (const asset of remote) {
    if (
      !pending.delete(asset.name) ||
      asset.state !== "uploaded" ||
      asset.digest !== "sha256:" + hashes.get(asset.name)
    )
      throw Error("unexpected or conflicting release asset: " + asset.name);
  }
  return [...pending];
}
function releaseFor(tag: string) {
  const matches = rows<{
    id: number;
    tag_name: string;
    draft: boolean;
    prerelease: boolean;
    name: string;
    body: string;
  }>(
    "releases?per_page=100",
    ".[] | {id,tag_name,draft,prerelease,name,body}",
  ).filter((r) => r.tag_name === tag);
  if (matches.length > 1) throw Error("ambiguous release for " + tag);
  return matches[0];
}
function publish(dir: string, tag: string, sha: string) {
  checkedTag(tag, sha);
  const { m, hashes } = inspectArtifacts(dir, tag);
  let release = releaseFor(tag);
  if (!release) {
    const notes = join(process.env.RUNNER_TEMP!, "dist-release-notes.md");
    writeFileSync(notes, m.announcement_github_body);
    gh(
      "release",
      "create",
      tag,
      "--repo",
      repo,
      "--verify-tag",
      "--draft",
      "--title",
      m.announcement_title,
      "--notes-file",
      notes,
    );
    release = releaseFor(tag);
  }
  if (
    !release ||
    release.prerelease ||
    release.name !== m.announcement_title ||
    release.body.trim() !== m.announcement_github_body.trim()
  )
    throw Error("release metadata differs from the approved manifest");
  const assets = () =>
    rows<Asset>(
      "releases/" + release.id + "/assets?per_page=100",
      ".[] | {name,digest,state}",
    );
  const pending = missing(hashes, assets());
  if (pending.length) {
    if (!release.draft) throw Error("published release has missing assets");
    gh(
      "release",
      "upload",
      tag,
      "--repo",
      repo,
      ...pending.map((name) => join(dir, name)),
    );
  }
  if (missing(hashes, assets()).length)
    throw Error("release is missing verified assets");
  checkedTag(tag, sha);
  if (release.draft)
    gh("release", "edit", tag, "--repo", repo, "--draft=false");
  console.log("Verified " + hashes.size + " assets for " + tag + " at " + sha);
}
if (process.argv[2] === "source") {
  const id = process.env.RESUME_RUN!;
  if (!/^[1-9]\d*$/.test(id)) throw Error("expected a release run ID");
  const path = "actions/runs/" + id;
  const run = api(path);
  validateProducer(
    run,
    rows(path + "/jobs?per_page=100", ".jobs[] | {name,conclusion,steps}"),
  );
  checkedTag(run.head_branch, run.head_sha);
  command("git", "merge-base", "--is-ancestor", run.head_sha, "HEAD");
  // Refuse recovery after the root release manifest changes.
  command("git", "diff", "--quiet", run.head_sha, "HEAD", "--", "Cargo.toml");
  appendFileSync(
    process.env.GITHUB_OUTPUT!,
    "tag=" + run.head_branch + "\nsha=" + run.head_sha + "\n",
  );
} else if (process.argv[2] === "publish") {
  publish(process.argv[3], process.env.RELEASE_TAG!, process.env.RELEASE_SHA!);
}
