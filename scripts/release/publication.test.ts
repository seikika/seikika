import { waitForAvailability } from "./prerequisites.ts";
import { test } from "node:test";
import assert from "node:assert/strict";
import { publishArtifacts } from "./publication.ts";

test("interrupted Rust -> npm -> Action delivery resumes from verified outputs", async () => {
  const plan = {
    artifacts: ["action", "npm", "rust"],
    prerequisites: [
      { from: "rust", to: "npm" },
      { from: "npm", to: "action" },
    ],
  };
  const remote = new Map<string, string>();
  const writes: string[] = [];
  let interrupt = true;
  const verify = async (name: string) => {
    if (!remote.has(name)) return false;
    if (remote.get(name) !== "approved-" + name) throw Error("digest conflict");
    return true;
  };
  const publish = async (name: string) => {
    if (name === "npm" && interrupt) throw Error("interrupted");
    writes.push(name);
    remote.set(name, "approved-" + name);
  };
  const selected = new Set(plan.artifacts);
  await assert.rejects(
    publishArtifacts(plan, new Set(["npm"]), verify, publish),
    /prerequisite unavailable/,
  );
  await assert.rejects(
    publishArtifacts(plan, new Set(["extra"]), verify, publish),
    /unplanned/,
  );
  await assert.rejects(
    publishArtifacts(plan, selected, verify, publish),
    /interrupted/,
  );
  assert.deepEqual(writes, ["rust"]);
  interrupt = false;
  await publishArtifacts(plan, selected, verify, publish);
  await publishArtifacts(plan, selected, verify, publish);
  assert.deepEqual(writes, ["rust", "npm", "action"]);
  remote.clear();
  remote.set("action", "something else");
  await assert.rejects(
    publishArtifacts(plan, selected, verify, publish),
    /digest conflict/,
  );
  assert.equal(writes.length, 3);
});

test("a slow registry read never repeats the accepted write", async () => {
  let ms = 0;
  const writes: string[] = [];
  const visible = async (name: string) =>
    writes.includes(name) && ms >= 300_000;
  await publishArtifacts(
    { artifacts: ["connector"], prerequisites: [] },
    new Set(["connector"]),
    visible,
    async (name) => {
      writes.push(name);
    },
    (check, timeout) =>
      waitForAvailability(check, timeout, async delay => { ms += delay; }, () => ms),
  );
  assert.equal(ms, 300_000);
  assert.deepEqual(writes, ["connector"]);
});

test("missing publication evidence holds dependent writes after ten minutes", async () => {
  const writes: string[] = [];
  let ms = 0;
  await assert.rejects(
    publishArtifacts(
      { artifacts: ["ui", "report"], prerequisites: [{ from: "ui", to: "report" }] },
      new Set(["ui", "report"]),
      async () => false,
      async name => { writes.push(name); },
      (check, timeout) =>
        waitForAvailability(check, timeout, async delay => { ms += delay; }, () => ms),
    ),
    /unavailable after 10 minutes: ui/,
  );
  assert.equal(ms, 600_000);
  assert.deepEqual(writes, ["ui"]);
});
