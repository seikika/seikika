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
