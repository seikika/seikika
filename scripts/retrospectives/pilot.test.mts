import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import test from "node:test";
import { collect, dueDate, enrolled, observation, portal } from "./github.mts";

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

test("the installed CLI names a completely omitted release review and distinguishes late, stale and lost evidence", () => {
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
    cpSync(
      "packages/release-retrospective",
      join(root, "packages/release-retrospective"),
      { recursive: true },
    );
    mkdirSync(dir, { recursive: true });
    cpSync(join(portal, "seikika.yaml"), join(dir, "seikika.yaml"));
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
      /release:seikika\/seikika\/271 \| due \|.*intervention, next-release, prior-learning/;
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
    const result = spawnSync(
      "seikika",
      [
        "assess",
        "brief",
        "release:seikika/seikika/271",
        "--portal",
        portal,
        "-o",
        "json",
      ],
      { cwd: root, encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    const brief = JSON.parse(result.stdout);
    const review = join(dir, brief.file);
    mkdirSync(dirname(review), { recursive: true });
    const candid = brief.template
      .replace('name: "", model: ""', 'name: "Fixture reviewer", model: "test"')
      .replace('at: ""', 'at: "2026-12-01"')
      .replaceAll(
        'reason: ""',
        'reason: "The failed run required intervention. Review the publication check before the next attempt."',
      );
    writeFileSync(review, candid);
    assert.match(runAudit("2026-12-08", 1), /date outside release history/);
    writeFileSync(review, candid.replace("2026-12-01", "2026-12-02"));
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
    assert.match(runAudit("2026-12-08", 1), /271 \| overdue.*intervention/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
