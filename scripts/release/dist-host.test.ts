import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { execFileSync, spawnSync } from "node:child_process";
import {
  mkdtempSync,
  readFileSync,
  writeFileSync,
  mkdirSync,
  rmSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { inspectArtifacts, missing, validateProducer } from "./dist-host.ts";

const sha = "a".repeat(40);
const tag = "v0.3.0";
const run = {
  path: ".github/workflows/release.yml",
  event: "workflow_dispatch",
  head_branch: tag,
  head_sha: sha,
  head_repository: { full_name: "seikika/seikika" },
  conclusion: "failure",
};
const jobs = [
  "plan",
  "build-local-artifacts (linux)",
  "build-global-artifacts",
  "host",
].map((name) => ({
  name,
  conclusion: name === "host" ? "failure" : "success",
  steps:
    name === "host"
      ? [{ name: "Create GitHub Release", conclusion: "failure" }]
      : [],
}));

test("only a tagged failed hosting run with successful builds supplies artifacts", () => {
  validateProducer(run, jobs);
  for (const change of [
    { event: "pull_request" },
    { head_branch: "main" },
    { head_repository: { full_name: "fork/seikika" } },
    { path: ".github/workflows/other.yml" },
  ])
    assert.throws(() => validateProducer({ ...run, ...change }, jobs));
  assert.throws(() =>
    validateProducer(
      run,
      jobs.filter((j) => j.name !== "plan"),
    ),
  );
  assert.throws(() =>
    validateProducer(
      run,
      jobs.map((j) =>
        j.name.startsWith("build-local") ? { ...j, conclusion: "skipped" } : j,
      ),
    ),
  );
  assert.throws(() =>
    validateProducer(
      run,
      jobs.map((j) => ({ ...j, steps: [] })),
    ),
  );
});
test("recover source only from an unchanged release tag and manifest on main", (t) => {
  const tmp = mkdtempSync(join(tmpdir(), "dist-host-source-"));
  t.after(() => rmSync(tmp, { recursive: true, force: true }));
  const git = (...args: string[]) =>
    execFileSync("git", args, { cwd: tmp, encoding: "utf8" }).trim();
  git("init", "--quiet", "--initial-branch=main");
  git("config", "user.name", "Release fixture");
  git("config", "user.email", "fixture@example.invalid");
  git("config", "commit.gpgsign", "false");
  const cargo = join(tmp, "Cargo.toml");
  writeFileSync(cargo, '[workspace.package]\nversion = "0.3.0"\n');
  git("add", "Cargo.toml");
  git("commit", "--quiet", "-m", "Release 0.3.0");
  const producer = git("rev-parse", "HEAD");
  git("tag", tag, producer);
  git("commit", "--quiet", "--allow-empty", "-m", "Unrelated change on main");
  const main = git("rev-parse", "HEAD");

  writeFileSync(join(tmp, "jobs"), jobs.map((job) => JSON.stringify(job)).join("\n"));
  writeFileSync(join(tmp, "gh"), `#!/bin/sh
set -eu
case "$*" in
  "api repos/seikika/seikika/actions/runs/42") cat producer.json ;;
  "api --paginate repos/seikika/seikika/actions/runs/42/jobs?per_page=100 --jq "*)
    cat jobs ;;
  "api repos/seikika/seikika/git/ref/tags/${tag}")
    printf '{"object":{"type":"commit","sha":"%s"}}\\n' "$(git rev-parse refs/tags/${tag})" ;;
  *) exit 2 ;;
esac
`, { mode: 0o755 });
  const script = fileURLToPath(new URL("./dist-host.ts", import.meta.url));
  const output = join(tmp, "github-output");
  function source(head: string) {
    writeFileSync(join(tmp, "producer.json"), JSON.stringify({ ...run, head_sha: head }));
    writeFileSync(output, "");
    return spawnSync(process.execPath, [script, "source"], {
      cwd: tmp, encoding: "utf8",
      env: { ...process.env, PATH: tmp + ":" + process.env.PATH,
        GITHUB_OUTPUT: output, RESUME_RUN: "42" },
    });
  }
  function refused(head: string, diagnostic: RegExp) {
    const result = source(head);
    assert.equal(result.status, 1, result.stderr);
    assert.match(result.stderr, diagnostic);
    assert.equal(readFileSync(output, "utf8"), "");
  }
  const approved = source(producer);
  assert.equal(approved.status, 0, approved.stderr);
  assert.equal(readFileSync(output, "utf8"), `tag=${tag}\nsha=${producer}\n`);

  git("tag", "-f", tag, main);
  refused(producer, /release tag changed/);

  git("switch", "--quiet", "-c", "divergent", producer);
  git("commit", "--quiet", "--allow-empty", "-m", "Unmerged producer");
  const divergent = git("rev-parse", "HEAD");
  git("tag", "-f", tag, divergent);
  git("switch", "--quiet", "main");
  refused(divergent, /Command failed: git merge-base --is-ancestor/);

  git("tag", "-f", tag, producer);
  writeFileSync(cargo, '[workspace.package]\nversion = "0.4.0"\n');
  git("commit", "--quiet", "-am", "Change the root release manifest");
  refused(producer, /Command failed: git diff --quiet/);
});

test("wait for a new draft, resume interrupted and rate-limited uploads, publish once", (t) => {
  const tmp = mkdtempSync(join(tmpdir(), "dist-host-test-"));
  t.after(() => rmSync(tmp, { recursive: true, force: true }));
  const assets = join(tmp, "assets");
  mkdirSync(assets);
  const sha256 = (s: string) => createHash("sha256").update(s).digest("hex");
  const manifest = {
    announcement_tag: tag,
    announcement_title: "0.3.0",
    announcement_github_body: "release notes",
    announcement_is_prerelease: false,
    releases: [{ app_version: "0.3.0" }],
    artifacts: {
      "cli.tar.gz": {
        checksums: { sha256: sha256("binary") },
        checksum: "cli.sha256",
      },
      "cli.sha256": {},
    },
  };
  writeFileSync(join(assets, "dist-manifest.json"), JSON.stringify(manifest));
  writeFileSync(join(assets, "cli.sha256"), sha256("binary") + "  cli.tar.gz");
  writeFileSync(join(assets, "cli.tar.gz"), "binary");
  const hashes = inspectArtifacts(assets, tag).hashes;
  assert.throws(() =>
    missing(hashes, [
      { name: "cli.tar.gz", state: "uploaded", digest: "sha256:incorrect" },
    ]),
  );
  // Reject extra, substituted (same count) and missing files without a checksum to catch them.
  const rejectInventory = () =>
    assert.throws(() => inspectArtifacts(assets, tag), /artifact inventory differs from manifest/);
  const unexpected = join(assets, "unlisted.txt");
  writeFileSync(unexpected, "stray");
  rejectInventory();
  const incomplete = { ...manifest, artifacts: { ...manifest.artifacts, "missing.txt": {} } };
  writeFileSync(join(assets, "dist-manifest.json"), JSON.stringify(incomplete));
  rejectInventory();
  rmSync(unexpected);
  rejectInventory();
  writeFileSync(join(assets, "dist-manifest.json"), JSON.stringify(manifest));
  // Each digest must protect the archive even when the other one agrees.
  const stale = structuredClone(manifest);
  stale.artifacts["cli.tar.gz"].checksums.sha256 = sha256("stale");
  writeFileSync(join(assets, "dist-manifest.json"), JSON.stringify(stale));
  assert.throws(() => inspectArtifacts(assets, tag), /manifest digest differs: cli\.tar\.gz/);
  writeFileSync(join(assets, "dist-manifest.json"), JSON.stringify(manifest));
  writeFileSync(join(assets, "cli.sha256"), sha256("stale") + "  cli.tar.gz");
  assert.throws(() => inspectArtifacts(assets, tag), /checksum file differs: cli\.tar\.gz/);
  writeFileSync(join(assets, "cli.sha256"), sha256("binary") + "  cli.tar.gz");
  writeFileSync(join(assets, "cli.tar.gz"), "wrong");
  assert.throws(() => inspectArtifacts(assets, tag), /manifest digest differs/);
  writeFileSync(join(assets, "cli.tar.gz"), "binary");
  const state = join(tmp, "state.json");
  writeFileSync(
    state,
    JSON.stringify({
      draft: true,
      created: false,
      creates: 0,
      releaseReadLag: 1,
      rateLimit: false,
      uploads: [],
      assets: [],
      publishes: 0,
      interrupt: true,
    }),
  );
  writeFileSync(
    join(tmp, "gh"),
    `#!/usr/bin/env node
const fs=require("node:fs"),crypto=require("node:crypto"),path=require("node:path");
const args=process.argv.slice(2), s=JSON.parse(fs.readFileSync(process.env.STATE)), save=()=>fs.writeFileSync(process.env.STATE,JSON.stringify(s));
if(args[0]==="api" && args.includes("POST")){
  const file=args[args.indexOf("--input")+1];
  const url=new URL(args[args.indexOf("POST")+1]);
  const name=path.basename(file);
  if (url.origin!=="https://uploads.github.com" || url.searchParams.get("name")!==name) process.exit(8);
  if(s.uploads.includes(name))process.exit(9);
  s.uploads.push(name);s.assets.push({name,state:"uploaded",digest:"sha256:"+crypto.createHash("sha256").update(fs.readFileSync(file)).digest("hex")});
  if(s.interrupt){s.interrupt=false;save();process.exit(1);}
  if(s.rateLimit){
    s.rateLimit=false;save();
    console.log("HTTP/2.0 403 Forbidden\\nRetry-After: 137\\n");
    console.error("HTTP 403: You have exceeded a secondary rate limit.");process.exit(1);
  }
  save();
} else if(args[0]==="api") {
  if(args.some(x=>x.includes("/git/ref/tags/"))) console.log(JSON.stringify({object:{type:"commit",sha:process.env.RELEASE_SHA}}));
  else if(args.some(x=>x.includes("/assets?"))) s.assets.forEach(a=>console.log(JSON.stringify(a)));
  else if(s.created) {
    if(s.releaseReadLag){s.releaseReadLag--;save();process.exit(0);}
    console.log(JSON.stringify({id:123,tag_name:"v0.3.0",draft:s.draft,prerelease:false,name:"0.3.0",body:"release notes",upload_url:"https://uploads.github.com/repos/seikika/seikika/releases/123/assets{?name,label}"}));
  }
} else if(args[0]+" "+args[1]==="release create") {s.created=true;s.creates++;save();}
else if(args[0]+" "+args[1]==="release edit"){s.draft=false;s.publishes++;save();}
else process.exit(2);
`,
    { mode: 0o755 },
  );
  const pauses = join(tmp, "pauses");
  const execute = () =>
    execFileSync(process.execPath, ["--input-type=module", "-e", `
      import { appendFileSync } from "node:fs";
      import { publish } from ${JSON.stringify(new URL("./dist-host.ts", import.meta.url).href)};
      await publish(process.env.ASSETS, process.env.RELEASE_TAG, process.env.RELEASE_SHA,
        async ms => appendFileSync(process.env.PAUSES, ms + "\\n"));
    `], {
      env: {
        ...process.env,
        PATH: tmp + ":" + process.env.PATH,
        STATE: state,
        PAUSES: pauses,
        ASSETS: assets,
        RELEASE_TAG: tag,
        RELEASE_SHA: sha,
        RUNNER_TEMP: tmp,
      },
      stdio: "pipe",
    });
  assert.throws(execute);
  const interrupted = JSON.parse(readFileSync(state, "utf8"));
  assert.equal(interrupted.draft, true);
  assert.equal(interrupted.uploads.length, 1);
  assert.equal(interrupted.creates, 1);
  assert.equal(readFileSync(pauses, "utf8").trim(), "500");
  writeFileSync(state, JSON.stringify({ ...interrupted, rateLimit: true }));
  execute();
  execute();
  const done = JSON.parse(readFileSync(state, "utf8"));
  assert.equal(done.draft, false);
  assert.equal(done.publishes, 1);
  assert.equal(done.uploads.length, 3);
  assert.equal(done.creates, 1);
  assert.match(readFileSync(pauses, "utf8"), /137000/);
});
