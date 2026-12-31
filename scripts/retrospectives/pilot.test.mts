import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import test from "node:test";
import { request } from "./audit.mts";
import { collect, dueDate, enrolled, observation, portal, releaseLanes } from "./github.mts";

const repository = "seikika/seikika";
const ref = (ref: string, repo = repository) => ({
  ref,
  repo: { full_name: repo },
});
const pr = {
  number: 271,
  head: ref("changeset-release/version-packages"),
  base: ref("main"),
  merged_at: "2026-12-01T16:11:02Z",
  created_at: "2026-12-01T00:07:46Z",
  html_url: "https://github.com/seikika/seikika/pull/271",
  merge_commit_sha: "f91c6a2b3101dea69487564d3f3ba532f2760bd9",
};
const run = {
  head_sha: pr.merge_commit_sha,
  path: ".github/workflows/publish-npm.yml",
  head_branch: "main",
  event: "push",
  run_attempt: 2,
  status: "completed",
  conclusion: "failure",
  id: 102,
  updated_at: "2026-12-04T19:00:00Z",
  html_url: "https://github.com/seikika/seikika/actions/runs/102",
};
test("cohort and delivery evidence use the authorized source and revision", () => {
  assert.ok(enrolled(pr));
  for (const other of [
    { number: 262 },
    { merged_at: null },
    { head: ref("other") },
    { base: ref("other") },
    { head: ref(pr.head.ref, "fork/repo") },
  ])
    assert.ok(!enrolled({ ...pr, ...other }));
  assert.equal(dueDate(run.updated_at), "2026-12-08");
  const observed = observation(pr, [
    run,
    { ...run, id: 103, event: "workflow_dispatch" },
    { ...run, id: 104, head_sha: "another" },
  ]);
  assert.equal(observed[0].attempt, 2);
  assert.deepEqual(
    observed.map((x) => x.conclusion),
    ["failure"],
  );
  assert.deepEqual(observation(pr, []), []);
});

test("recovery and Stable docs follow the approved revision across main changes", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "release-retro-linked-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const tagged = {
    ...run, id: 101, html_url: run.html_url.replace(/102$/, "101"),
    path: ".github/workflows/release.yml", head_branch: "v0.9.0",
    event: "workflow_dispatch", run_attempt: 1, updated_at: "2026-12-01T17:50:00Z",
  };
  const dispatched = {
    ...tagged, head_sha: "b".repeat(40), head_branch: "main",
    head_repository: { full_name: repository }, created_at: "2026-12-01T17:51:00Z",
    conclusion: "success", display_title: "Resume GitHub Release run 101",
    id: 201, html_url: tagged.html_url.replace(/101$/, "201"),
    updated_at: "2026-12-01T18:15:00Z", run_attempt: 2,
  };
  const docs = {
    ...dispatched, path: ".github/workflows/pages.yml", id: 301,
    html_url: tagged.html_url.replace(/101$/, "301"),
    display_title: "Stable docs for release run 201 at " + pr.merge_commit_sha,
    updated_at: "2026-12-01T18:26:00Z", created_at: "2026-12-01T18:15:00Z",
    run_attempt: 1,
  };
  type Job = { name: string; completed_at: string | null; conclusion: string | null };
  const job = (name: string, completed_at: string): Job => ({ name, completed_at, conclusion: "success" });
  const jobs = (id: number) => id === 201 ? [
    job("custom-image / image", "2026-12-01T18:15:00Z"),
    job("custom-mise / mise smoke", "2026-12-01T18:13:00Z"),
    job("custom-mise / Consumer actions smoke (ubuntu-latest)", "2026-12-01T18:13:12Z"),
    job("custom-mise / Consumer actions smoke (ubuntu-24.04-arm)", "2026-12-01T18:13:59Z"),
  ] : id === 301 ? [job("deploy", "2026-12-01T18:26:00Z")] : [];
  const measure = (dispatches: Parameters<typeof observation>[2], checks = jobs) => {
    const runs = observation(pr, [tagged], dispatches, checks);
    collect([pr], () => ({ runs, lanes: { portable: true, npm: false } }), dir);
    return JSON.parse(readFileSync(join(dir, "attempts.ndjson"), "utf8")).data.delivery;
  };
  const delivery = measure([docs, dispatched]);
  assert.equal(delivery.candidateMinutes, 963);
  assert.equal(delivery.distributionMinutes, 124);
  assert.equal(delivery.docsMinutes, 135); // Historical deployment without a live guide check.
  const publish = job("publish-pages", "2026-12-01T18:24:00Z");
  const verify = job("verify-guides", "2026-12-01T18:25:00Z");
  const minutes = (steps: Job[]) =>
    measure([docs, dispatched], id => id === 301 ? steps : jobs(id)).docsMinutes;
  assert.equal(minutes([publish, verify]), 134);
  assert.equal(minutes([publish]), null);
  assert.equal(minutes([verify]), null);
  assert.equal(minutes([publish, verify, verify]), null);
  assert.equal(minutes([publish, { ...verify, conclusion: "failure" }]), null);
  assert.equal(delivery.reruns, 1);
  assert.deepEqual(delivery.runs.map((r: { sourceRun?: number }) => r.sourceRun), [undefined, 101, 201]);

  for (const wrong of [
    { ...docs, display_title: docs.display_title.replace(pr.merge_commit_sha, "f".repeat(40)) },
    { ...docs, display_title: "Stable docs for release run 123 at " + pr.merge_commit_sha },
    { ...docs, head_repository: { full_name: "fork/seikika" } },
    { ...docs, status: "completed", conclusion: "failure", id: 302,
      html_url: tagged.html_url.replace(/101$/, "302") },
  ]) {
    const result = measure([dispatched, wrong]);
    assert.equal(result.distributionMinutes, 124);
    assert.equal(result.docsMinutes, null);
  }
  const withoutImage = measure([docs, dispatched], id =>
    jobs(id).filter(check => check.name !== "custom-image / image"));
  assert.equal(withoutImage.distributionMinutes, null);
  assert.equal(withoutImage.docsMinutes, 135);
  const pendingImage = measure([docs, { ...dispatched, status: "in_progress", conclusion: null,
    updated_at: "2026-12-01T18:04:00Z" }], id =>
    jobs(id).map(check => check.name === "custom-image / image"
      ? { ...check, conclusion: null, completed_at: null } : check));
  assert.equal(pendingImage.distributionMinutes, null);
  assert.equal(pendingImage.docsMinutes, 135);
  const slowImage = measure([docs, { ...dispatched, updated_at: "2026-12-01T18:42:00Z" }], id =>
    jobs(id).map(check => check.name === "custom-image / image"
      ? { ...check, completed_at: "2026-12-01T18:42:00Z" } : check));
  assert.equal(slowImage.distributionMinutes, 151);
  assert.equal(slowImage.docsMinutes, 135);
  const unrelated = measure([docs, { ...dispatched, path: ".github/workflows/publish-crates.yml" }]);
  assert.equal(unrelated.distributionMinutes, null);
  assert.equal(unrelated.docsMinutes, null);

  mkdirSync(join(dir, "archive"));
  const archive = join(dir, "archive/271.json");
  for (const workflow of [".github/workflows/publish-crates.yml", run.path]) {
    const forged = structuredClone(delivery.runs);
    forged[0].workflow = workflow;
    writeFileSync(archive, JSON.stringify({
      revision: pr.merge_commit_sha,
      runs: forged,
      lanes: delivery.lanes,
    }));
    assert.throws(() => collect([pr], () => [], dir), /Invalid publication run/);
  }
  const forged = structuredClone(delivery.runs);
  forged[0].workflow = ".github/workflows/publish-crates.yml";
  forged[1].workflow = forged[0].workflow;
  writeFileSync(archive, JSON.stringify({
    revision: pr.merge_commit_sha,
    runs: forged,
    lanes: delivery.lanes,
  }));
  assert.throws(() => collect([pr], () => [], dir), /Invalid publication run/);
});

test("the clause audit names a completely omitted release review and distinguishes late, stale and lost evidence", () => {
  const root = mkdtempSync(join(tmpdir(), "release-retro-consumer-"));
  const dir = join(root, portal);
  const auditPath = resolve("scripts/retrospectives/audit.mts");
  const runAudit = (date: string, code: number) => {
    const result = spawnSync(
      process.execPath,
      [
        "--input-type=module",
        "-e",
        "import {audit} from " +
          JSON.stringify(auditPath) +
          "; process.exitCode = audit(" +
          JSON.stringify(date) +
          ")",
      ],
      { cwd: root, encoding: "utf8" },
    );
    const output = result.stdout + result.stderr;
    assert.equal(result.status, code, output);
    return output;
  };
  try {
    mkdirSync(dir, { recursive: true });
    mkdirSync(join(dir, "archive"));
    for (const runs of [
      undefined,
      [{ ...observation(pr, [run])[0], workflow: ".github/workflows/ci.yml" }],
      [
        {
          ...observation(pr, [run])[0],
          url: "https://github.com/seikika/seikika/actions/runs/invalid",
        },
      ],
      [{}],
      [{ ...observation(pr, [run])[0], attempt: -1 }],
    ]) {
      writeFileSync(
        join(dir, "archive/271.json"),
        JSON.stringify({ revision: pr.merge_commit_sha, runs }),
      );
      assert.throws(
        () => collect([pr], () => [], dir),
        /Invalid (release evidence|publication run)/,
      );
    }
    for (const runs of [
      [],
      observation(pr, [{ ...run, status: "in_progress", conclusion: null }]),
    ]) {
      writeFileSync(
        join(dir, "archive/271.json"),
        JSON.stringify({ revision: pr.merge_commit_sha, runs }),
      );
      collect([pr], () => [], dir);
      assert.match(runAudit("2026-12-03", 0), /observed publication unknown/);
    }
    writeFileSync(
      join(dir, "archive/271.json"),
      JSON.stringify({
        revision: pr.merge_commit_sha,
        runs: observation(pr, [{ ...run, updated_at: "2026-12-02T02:00:00Z" }]),
      }),
    );
    const archive = () => {
      throw Error("Archived evidence was fetched again");
    };
    collect([pr], archive, dir);
    const expected =
      /release:seikika\/seikika\/271 \| due \|.*release-learning unknown/;
    assert.match(runAudit("2026-12-03", 0), expected);
    assert.match(runAudit("2026-12-05", 1), /271 \| overdue/);
    assert.throws(() => collect([], archive, dir), /inventory lost/);
    const newer = {
      ...pr,
      number: 319,
      merge_commit_sha: "c".repeat(40),
      html_url: "https://example.org/319",
    };
    const reconcile = () =>
      collect(
        [newer, pr],
        (p) => observation(p, [{ ...run, head_sha: p.merge_commit_sha }]),
        dir,
      );
    reconcile();
    const before = readFileSync(join(dir, "attempts.ndjson"), "utf8");
    reconcile();
    assert.equal(readFileSync(join(dir, "attempts.ndjson"), "utf8"), before);
    const measured = JSON.parse(before.split("\n")[0]).data;
    const review = join(dir, "reviews", "271.json");
    mkdirSync(dirname(review), { recursive: true });
    const account = {
      ...request(measured), reviewer: "Fixture reviewer", reviewed: "2026-12-01",
      intervention: "Recovered the installer after the failed upload.",
      action: "Test each archive on a clean host.",
      prior: "The previous installer check did not cover a partial upload.",
    };
    const candid = JSON.stringify(account);
    writeFileSync(review, candid);
    assert.match(runAudit("2026-12-08", 1), /date outside release history/);
    writeFileSync(review, JSON.stringify({ ...account, reviewed: "2026-12-02" }));
    const mixed = runAudit("2026-12-08", 0);
    assert.match(mixed, /271 \| reviewed on time/);
    assert.match(mixed, /319 \| due /);
    assert.match(mixed, /1\/2 enrolled/);
    assert.match(runAudit("2026-12-09", 1), /319 \| overdue/);
    writeFileSync(
      review,
      readFileSync(review, "utf8").replace("2026-12-02", "2026-12-05"),
    );
    assert.match(runAudit("2026-12-08", 0), /271 \| reviewed late/);
    for (const patch of [
      {clause: "0".repeat(64)}, {observation: "1".repeat(64)}, {release: "seikika/seikika/319"},
      {reviewer: ""}, {prior: " "}, {intervention: ""}, {action: ""}, {source: "unrelated"},
    ]) {
      writeFileSync(review, JSON.stringify({...account, reviewed: "2026-12-02", ...patch}));
      assert.match(runAudit("2026-12-08", 1), /271 \| overdue/);
    }
    writeFileSync(review, JSON.stringify({...account, reviewed: "2026-12-02"}));
    const rows = before.trim().split("\n");
    writeFileSync(join(dir, "attempts.ndjson"), rows[0] + "\n");
    assert.match(
      runAudit("2026-12-08", 1),
      /missing.*release:seikika\/seikika\/319/,
    );
    const changed = JSON.parse(rows[0]);
    changed.data.delivery.reruns++;
    writeFileSync(
      join(dir, "attempts.ndjson"),
      JSON.stringify(changed) + "\n" + rows[1] + "\n",
    );
    assert.match(runAudit("2026-12-08", 1), /Changed observation/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("connector-only releases have delivery lanes and Python smoke evidence", () => {
  assert.deepEqual(releaseLanes(["extensions/connectors/node/package.json"]),
    { portable: false, npm: true, python: false });
  const lanes = releaseLanes(["extensions/connectors/python/pyproject.toml"]);
  assert.deepEqual(lanes, { portable: false, npm: false, python: true });
  const python = { ...run, path: ".github/workflows/publish-pypi.yml", conclusion: "success" };
  assert.equal(observation(pr, [python])[0].verifiedAt, undefined);
  const runs = observation(pr, [python], [], () => [
    { name: "registry-smoke", conclusion: "success", completed_at: python.updated_at },
  ]);
  assert.equal(runs[0].verifiedAt, python.updated_at);
  const dir = mkdtempSync(join(tmpdir(), "release-python-"));
  try {
    collect([pr], () => ({ runs, lanes }), dir);
    const result = JSON.parse(readFileSync(join(dir, "attempts.ndjson"), "utf8")).data.delivery;
    assert.equal(result.distributionMinutes, result.pythonMinutes);
    assert.ok(result.pythonMinutes > 0);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

import { candidate, capacity } from "./recovery.mts";
import { registryChecks } from "./github.mts";

const parallelChecks = ["ubuntu-24.04", "ubuntu-24.04-arm", "macos-15",
  "macos-15-intel-portal", "macos-15-intel-connectors", "windows-2025-cli", "windows-2025-tools",
  "windows-2025-stdio", "windows-2025-scim"].map(os => "registry-smoke / Smoke (" + os + ", locked)");
import { goals, guest, recoveredTag, status } from "./status.mts";

test("only an unassigned registry runner can recover, at most twice", () => {
  const failed = { ...run, path: ".github/workflows/publish-crates.yml",
    head_repository: { full_name: repository } };
  const jobs = ["gate", "package", "publish", "registry-smoke / version", ...registryChecks].map(
    (name, id) => ({ name, id: id + 1, conclusion: "success", runner_name: "hosted", steps: [{}], run_attempt: 2 }));
  const skipped = { ...jobs[0], id: 100, name: "release-tag", conclusion: "skipped" };
  const missed = { ...jobs.pop()!, conclusion: "cancelled", runner_name: "", steps: [] };
  const all = [...jobs, skipped, missed];
  assert.equal(candidate(failed, all, all), missed.id);
  // 0.17 used attempt 1 on a gate failure. Registry capacity cancellations
  // on attempts 2 and 3 both qualify. Attempt 4 exhausts this job's budget.
  const second = { ...missed, id: 101, run_attempt: 3 };
  const third = { ...missed, id: 102, run_attempt: 4 };
  const next = [...jobs, skipped, second];
  assert.equal(candidate({ ...failed, run_attempt: 3 }, next, [...all, second]), second.id);
  assert.equal(candidate({ ...failed, run_attempt: 4 }, [...jobs, skipped, third],
    [...all, second, third]), undefined);
  assert.equal(candidate(failed, all, []), undefined);
  assert.equal(candidate(failed, all, [...all, { ...missed, steps: [{}] }]), undefined);

  const good = (name: string) => ({ ...jobs[0], name });
  const ci = { ...failed, path: ".github/workflows/ci.yml" };
  const mac = { ...missed, name: "embedded UI (macos-15)" };
  const main = [good("changes"), good("embedded UI (windows-2025)"),
    good("embedded UI (macos-15-intel)"), mac, { ...good("merge-readiness"), conclusion: "failure" }];
  assert.equal(candidate(ci, main, main), mac.id);
  assert.equal(candidate(ci, [...main, { ...good("rust"), conclusion: "failure" }], main), undefined);
  assert.equal(candidate({ ...ci, event: "pull_request" }, main, main), undefined);

  const windows = "registry-smoke / Smoke (windows-2025, locked)";
  const split = [...jobs, skipped, good("registry-smoke / Smoke (windows-2025-connectors, locked)"),
    good("registry-smoke / Smoke (windows-2025-cli, locked)"),
    { ...missed, name: "registry-smoke / Smoke (windows-2025-tools, locked)" },
    { ...skipped, name: windows }];
  assert.equal(candidate(failed, split, split), missed.id);
  assert.equal(candidate(failed, split.slice(0,-1), split), undefined);
  for (const name of parallelChecks) {
    const current = [...jobs.slice(0, 4), skipped, { ...skipped, name: windows },
      ...parallelChecks.map(key => key === name ? { ...missed, name } : good(key))];
    assert.equal(candidate(failed, current, current), missed.id);
    assert.equal(candidate(failed, current.slice(0, -1), current), undefined);
    assert.equal(candidate(failed, current.map(j => j.name === name ? { ...j, steps: [{}] } : j),
      current), undefined);
  }
  assert.ok(capacity(["The job was not acquired by Runner of type hosted even after multiple attempts"]));
  assert.ok(!capacity(["cancelled by a user", "capacity constraints"]));
  for (const change of [{ run_attempt: 3 }, { head_repository: { full_name: "other" } },
    { head_branch: "other" }, { event: "workflow_dispatch" }, { status: "in_progress" }]) {
    assert.equal(candidate({ ...failed, ...change }, all, all), undefined);
  }
  for (const change of [{ name: "publish" }, { runner_name: "assigned" }, { steps: [{}] },
    { conclusion: "failure" }, { run_attempt: 1 }]) {
    assert.equal(candidate(failed, [...jobs, skipped, { ...missed, ...change }], all), undefined);
  }
  assert.equal(candidate(failed, [...all, missed], all), undefined);
  assert.equal(candidate(failed, all.filter(j => j.name !== "publish"), all), undefined);
});

test("all five distinct registry installs and tagging are necessary for a green release status", () => {
  const publish = { ...run, path: ".github/workflows/publish-crates.yml", conclusion: "success" };
  const jobs = [...registryChecks, "release-tag"].map(name =>
    ({ name, completed_at: run.updated_at, conclusion: "success" }));
  function states(rows: typeof jobs) {
    const snapshot = { lanes: { portable: true, npm: false, python: false },
      runs: observation(pr, [publish], [], () => rows) };
    return status(snapshot, new Map([[run.id, rows]])).map(row => row.state);
  }
  assert.deepEqual(states(jobs), ["verified", "unobserved", "unobserved"]);
  const split = [...jobs, { ...jobs[0], name: "prepare" }];
  assert.equal(states(split)[0], "unconfirmed");
  assert.equal(states([...split, { ...jobs[0],
    name: "registry-smoke / Smoke (windows-2025-connectors, locked)" }])[0], "verified");
  const tools = ["connectors", "tools", "cli"].map(key => ({ ...jobs[0],
    name: "registry-smoke / Smoke (windows-2025-" + key + ", locked)" }));
  assert.equal(states([...split, ...tools])[0], "verified");
  for (const absent of tools)
    assert.equal(states([...split, ...tools.filter(j => j !== absent)])[0], "unconfirmed");
  const current = [...parallelChecks, "registry-smoke / Smoke (windows-2025, locked)", "release-tag"]
    .map(name => ({ ...jobs[0], name }));
  assert.equal(states(current)[0], "verified");
  for (const row of current) {
    assert.equal(states(current.filter(j => j !== row))[0], "unconfirmed");
    assert.equal(states([...current, row])[0], "unconfirmed");
    for (const conclusion of ["failure", "cancelled", "skipped"])
      assert.equal(states(current.map(j => j === row ? { ...j, conclusion } : j))[0], "unconfirmed");
  }
  const queued = { ...publish, status: "queued", conclusion: null };
  assert.equal(observation(pr, [queued], [], () => jobs)[0].verifiedAt, undefined);
  for (const other of [jobs.slice(1), [...jobs.slice(1), jobs[1]],
    [...jobs, jobs[0]], [{ ...jobs[0], conclusion: "cancelled" }, ...jobs.slice(1)]]) {
    assert.equal(states(other)[0], "unconfirmed");
  }
});

test("a green distribution cannot substitute for live guest evidence", async () => {
  const expected = "b7d665056080";
  const report = { snapshot: "64342." + expected, viewerMethod: "guest",
    children: [{ key: "seikika/seikika", report: { scorecards: { repo: {} } } }] };
  const probe = (value: unknown) => guest(expected, async () => Response.json(value));
  assert.equal((await probe(report)).state, "verified");
  for (const change of [{ snapshot: "62201.8bfb7dfbf3bd" }, { children: [] }, { viewerMethod: "admin" }])
    assert.equal((await probe({ ...report, ...change })).state, "unconfirmed");
  assert.equal((await guest(expected, async () => new Response("", { status: 503 }))).state, "unavailable");
});

test("the clock includes missing lanes and never rounds a late release into a pass", () => {
  const row = { name: "publish-crates", state: "verified", run: "https://example.org/1",
    attempt: 1, checks: undefined, pendingOrFailed: [] };
  const merged = "2026-01-01T12:00:00Z";
  const check = (second: string, missing = false) => goals(merged,
    missing ? [row, { ...row, name: "pages", state: "unobserved" }] : [row],
    new Map([[1, [{ name: "publish", conclusion: "success", completed_at: "2026-01-01T12:30:" + second + "Z" }]]]),
    [{ url: row.run, workflow: "publish-crates", attempt: 2, status: "completed", conclusion: "success",
       updatedAt: "2026-01-01T13:00:00Z", verifiedAt: "2026-01-01T12:45:" + second + "Z" }]);
  assert.equal(check("00").packages.state, "met");
  assert.equal(check("00").verified.state, "met");
  assert.equal(check("01").packages.state, "missed");
  assert.equal(check("01").verified.state, "missed");
  assert.equal(check("00", true).verified.state, "unconfirmed");
  assert.equal(check("00").reruns, 1);
});

test("a manually pushed tag needs the approved source, all installs, checksums and one verified release", () => {
  const sha = pr.merge_commit_sha;
  const tag = "v0.17.0";
  const url = run.html_url + "1";
  const success = (name: string) => ({ name, conclusion: "success", completed_at: run.updated_at });
  const tagJob = { ...success("release-tag"), conclusion: "failure", steps: [
    success("Match the published crate checksums before tagging"),
    { name: "Tag the reviewed commit and start cargo-dist", conclusion: "failure" },
  ] };
  const jobs = [...["prepare", "gate", "package", "publish", "image-rehearsal / image rehearsal",
    "registry-smoke / version", ...registryChecks, "registry-smoke / Smoke (windows-2025-connectors, locked)"]
    .map(success), tagJob];
  const rust = { ...run, path: ".github/workflows/publish-crates.yml" };
  const release = { ...run, id: 1021, path: ".github/workflows/release.yml", head_branch: tag,
    created_at: run.updated_at, html_url: url, conclusion: "success" };
  const installs = ["custom-mise / mise smoke", "custom-mise / Consumer actions smoke (ubuntu-latest)",
    "custom-mise / Consumer actions smoke (ubuntu-24.04-arm)", "custom-image / image"].map(success);
  const snapshot = { lanes: releaseLanes(["Cargo.toml"]),
    runs: observation(pr, [rust, release], [], id => id === rust.id ? jobs : installs) };
  const responses = {
    ["contents/Cargo.toml?ref=" + sha]: { content: Buffer.from('[workspace.package]\nversion = "0.17.0"\n').toString("base64") },
    ["git/ref/tags/" + tag]: { ref: "refs/tags/" + tag, object: { type: "commit", sha } },
    ["actions/workflows/release.yml/runs?branch=" + tag + "&per_page=100"]: { total_count: 1, workflow_runs: [release] },
    ["releases/tags/" + tag]: { tag_name: tag, draft: false, prerelease: false, published_at: run.updated_at },
  };
  const check = (rows = jobs, overrides = {}, source = snapshot) =>
    recoveredTag(sha, source, new Map([[rust.id, rows]]), path => [{ ...responses, ...overrides }[path]]);
  const evidence = check();
  assert.equal(evidence?.tag, tag);
  assert.equal(snapshot.runs[0].conclusion, "failure");
  assert.equal(status(snapshot, new Map([[rust.id, jobs]]), evidence)[0].state, "verified");
  for (const job of jobs) assert.equal(check(jobs.filter(j => j !== job)), undefined);
  assert.equal(check([...jobs.slice(0, -1), { ...tagJob, steps: tagJob.steps.slice(1) }]), undefined);
  assert.equal(check(jobs, {}, { ...snapshot, runs: snapshot.runs.slice(0, 1) }), undefined);
  for (const wrong of [{ head_sha: "other" }, { head_branch: "other" }, { event: "workflow_dispatch" },
    { created_at: pr.created_at }, { conclusion: "failure" }])
    assert.equal(check(jobs, { ["actions/workflows/release.yml/runs?branch=" + tag + "&per_page=100"]:
      { total_count: 1, workflow_runs: [{ ...release, ...wrong }] } }), undefined);
  assert.equal(check(jobs, { ["actions/workflows/release.yml/runs?branch=" + tag + "&per_page=100"]:
    { total_count: 2, workflow_runs: [release, release] } }), undefined);
  assert.equal(check(jobs, { ["git/ref/tags/" + tag]: { ref: "refs/tags/" + tag,
    object: { type: "commit", sha: "moved" } } }), undefined);
  assert.equal(check(jobs, { ["releases/tags/" + tag]: { draft: true } }), undefined);
});

import { waitForInstallers } from "./installers.mts";

test("early Pages preparation cannot authorize Stable from missing or unrelated installer evidence", async () => {
  const sha = pr.merge_commit_sha;
  const direct = { ...run, path: ".github/workflows/release.yml", head_branch: "v0.17.0",
    repository: { full_name: repository }, head_repository: { full_name: repository },
    status: "in_progress", conclusion: null };
  const checks = ["custom-mise / mise smoke", "custom-mise / Consumer actions smoke (ubuntu-latest)",
    "custom-mise / Consumer actions smoke (ubuntu-24.04-arm)"].map(name =>
      ({ name, completed_at: run.updated_at, conclusion: "success" }));
  const read = (source = {}, jobs: object[] = checks, original = {}, count = jobs.length) => (path: string) => {
    if (path === "actions/runs/102") return [{ ...direct, ...source }];
    if (path === "actions/runs/99") return [{ ...direct, id: 99, conclusion: "failure", ...original }];
    assert.equal(path, "actions/runs/102/jobs?filter=latest&per_page=20");
    return [{ total_count: count, jobs }];
  };
  let waits = 0;
  const pause = async () => { waits++; };
  await waitForInstallers("102", sha, path => read({}, waits ? checks : [])(path), pause);
  assert.equal(waits, 1);
  for (const change of [{ id: 12 }, { path: ".github/workflows/ci.yml" }, { head_sha: "f".repeat(40) },
    { head_branch: "main" }, { event: "pull_request" }, { head_repository: { full_name: "fork/repo" } },
    { repository: { full_name: "fork/repo" } }, { conclusion: "cancelled" }])
    await assert.rejects(waitForInstallers("102", sha, read(change), pause));
  for (const missing of checks) {
    const partial = checks.filter(check => check !== missing);
    for (const jobs of [partial, [...checks, missing], [...partial, { ...missing, completed_at: null }],
      [...partial, { ...missing, conclusion: "failure" }], [...partial, { ...missing, conclusion: "skipped" }]])
      await assert.rejects(waitForInstallers("102", sha, read({ status: "completed", conclusion: "success" }, jobs), pause));
  }
  await assert.rejects(waitForInstallers("102", sha, read({}, checks, {}, 4), pause), /Incomplete/);
  await assert.rejects(waitForInstallers("102", "", read(), pause), /revision/);
  await assert.rejects(waitForInstallers("../102", sha, read(), pause), /run ID/);
  let attempts = 0;
  await assert.rejects(waitForInstallers("102", sha, path =>
    read({ run_attempt: ++attempts })(path), pause), /changed attempt/);
  const resume = { event: "workflow_dispatch", head_branch: "main", head_sha: "d".repeat(40),
    display_title: "Resume GitHub Release run 99" };
  const restored = [...checks, { ...checks[0], name: "recover-host" }];
  await waitForInstallers("102", sha, read(resume, restored), pause);
  await assert.rejects(waitForInstallers("102", sha, read(resume, restored, { head_sha: "e".repeat(40) }), pause));
  await assert.rejects(waitForInstallers("102", sha, read(resume, restored, { conclusion: "success" }), pause));
  await assert.rejects(waitForInstallers("102", sha, read({ ...resume, status: "completed" }), pause));
  assert.equal(waits, 1);
  await assert.rejects(waitForInstallers("102", sha, read({}, []), pause), /Missing/);
  assert.equal(waits, 31);
});
