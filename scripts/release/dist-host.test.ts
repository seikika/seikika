import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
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
test("resume a partial upload, check every recorded asset, publish once", (t) => {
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
  writeFileSync(join(assets, "cli.tar.gz"), "wrong");
  assert.throws(() => inspectArtifacts(assets, tag));
  writeFileSync(join(assets, "cli.tar.gz"), "binary");
  const state = join(tmp, "state.json");
  writeFileSync(
    state,
    JSON.stringify({
      draft: true,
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
if(args[0]==="api") {
  if(args.some(x=>x.includes("/git/ref/tags/"))) console.log(JSON.stringify({object:{type:"commit",sha:process.env.RELEASE_SHA}}));
  else if(args.some(x=>x.includes("/assets?"))) s.assets.forEach(a=>console.log(JSON.stringify(a)));
  else console.log(JSON.stringify({id:123,tag_name:"v0.3.0",draft:s.draft,prerelease:false,name:"0.3.0",body:"release notes"}));
} else if(args[0]+" "+args[1]==="release upload") {
  for(const f of args.filter(x=>x.startsWith(process.env.ASSETS+"/"))){
    const name=path.basename(f);
    if(s.uploads.includes(name))process.exit(9);
    s.uploads.push(name);s.assets.push({name,state:"uploaded",digest:"sha256:"+crypto.createHash("sha256").update(fs.readFileSync(f)).digest("hex")});
    if(s.interrupt){s.interrupt=false;save();process.exit(1);}
  }
  save();
} else if(args[0]+" "+args[1]==="release edit"){s.draft=false;s.publishes++;save();}
else process.exit(2);
`,
    { mode: 0o755 },
  );
  const script = fileURLToPath(new URL("./dist-host.ts", import.meta.url));
  const execute = () =>
    execFileSync(process.execPath, [script, "publish", assets], {
      env: {
        ...process.env,
        PATH: tmp + ":" + process.env.PATH,
        STATE: state,
        ASSETS: assets,
        RELEASE_TAG: tag,
        RELEASE_SHA: sha,
        RUNNER_TEMP: tmp,
      },
      stdio: "pipe",
    });
  assert.throws(execute);
  assert.equal(JSON.parse(readFileSync(state, "utf8")).draft, true);
  execute();
  execute();
  const done = JSON.parse(readFileSync(state, "utf8"));
  assert.equal(done.draft, false);
  assert.equal(done.publishes, 1);
  assert.equal(done.uploads.length, 3);
});
