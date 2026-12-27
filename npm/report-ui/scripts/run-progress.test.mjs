import assert from "node:assert/strict";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";
const root = fileURLToPath(new URL("../../../", import.meta.url));
const vite = await createServer({ root, configFile: false, server: { middlewareMode: true, ws: false }, appType: "custom" });
after(() => vite.close());
const { externalLinks, otherOutputs, progressHeading, progressSteps, runOutputs, timeTaken } = await vite.ssrLoadModule("/npm/report-ui/src/lib/run-progress.ts");
const people = ids => ids.map(id => id.replace(/^\w+:/, "")).join(", ");
const steps = run => progressSteps({ id: "run", ...run }, people).map(({ id, state }) => id + " " + state);
const detail = (run, id) => progressSteps({ id: "run", ...run }, people).find(step => step.id === id)?.detail;
const at = (...states) => states.map(state => typeof state === "string" ? { at: "", state } : { at: "", ...state });

test("a request waits, runs, is checked and ends", () => {
  const waiting = { state: "awaiting_approval", pending_approvers: ["group:payments"], events: at("confirmed", "awaiting_approval") };
  assert.deepEqual(steps(waiting), ["sent done", "approval current", "change todo", "check todo"]);
  assert.equal(detail(waiting, "approval"), "Waiting for payments. Nothing has changed yet.");
  const approved = [...waiting.events, ...at({ state: "approved", by: "user:bob" })];
  assert.deepEqual(steps({ state: "dispatched", events: [...approved, ...at("dispatched")] }), ["sent done", "approval done", "change current", "check todo"]);
  assert.equal(detail({ state: "dispatched", events: approved }, "approval"), "Approved by bob.");
  const finished = [...approved, ...at("dispatched", "executor_succeeded")];
  assert.deepEqual(steps({ state: "verifying", events: [...finished, ...at("verifying")] }), ["sent done", "approval done", "change done", "check current"]);
  assert.deepEqual(steps({ state: "succeeded", events: [...finished, ...at("verifying", "succeeded")] }), ["sent done", "approval done", "change done", "check done"]);
});

test("a request that needs nobody's approval has no such step", () => {
  assert.deepEqual(steps({ state: "running", events: at("confirmed", "running") }), ["sent done", "change current", "check todo"]);
  assert.deepEqual(steps({ state: "confirmed" }), ["sent done", "change current", "check todo"]);
});

test("the step where a request stopped says why", () => {
  const events = at("confirmed", "awaiting_approval");
  const rejected = { state: "rejected", events: [...events, ...at({ state: "rejected", by: "user:bob", note: "Use the shared one." })] };
  assert.deepEqual(steps(rejected), ["sent done", "approval stopped", "change todo", "check todo"]);
  assert.equal(detail(rejected, "approval"), "Refused by bob. Use the shared one.");
  assert.deepEqual(steps({ state: "cancelled", events: [...events, ...at("cancelled")] }), ["sent done", "approval stopped", "change todo", "check todo"]);
  const failed = { state: "failed", error: "The name is taken.", events: at("confirmed", "dispatched", "failed") };
  assert.deepEqual(steps(failed), ["sent done", "change stopped", "check todo"]);
  assert.equal(detail(failed, "change"), "The name is taken.");
  const unmet = { state: "failed", error: "The condition did not hold.", events: at("dispatched", "executor_succeeded", "verifying", "failed") };
  assert.deepEqual(steps(unmet), ["sent done", "change done", "check stopped"]);
  assert.equal(detail(unmet, "check"), "The condition did not hold.");
});

test("a result nobody saw is never called done", () => {
  const unseen = { state: "unverified", events: at("dispatched", "executor_succeeded", { state: "unverified", note: "the action declares no check" }) };
  assert.deepEqual(steps(unseen), ["sent done", "change done", "check stopped"]);
  assert.equal(detail(unseen, "check"), "The portal could not confirm the result: the action declares no check.");
  assert.equal(progressHeading("unverified"), "Finished, but not confirmed");
  assert.equal(progressHeading("a-new-state"), "In progress");
});

test("links come from every portal the run passed through, once, and only to the web", () => {
  const href = "https://forge.example/pr/1";
  assert.deepEqual(externalLinks({ outputs: { review: { url: href }, pipeline: "javascript:void(0)" }, child: { outputs: { workflow_run: href, external: { url: "https://forge.example/repo" } } } }),
    [{ href, label: "Open change proposal" }, { href: "https://forge.example/repo", label: "Open result in source system" }]);
  assert.deepEqual(externalLinks(undefined), []);
});

test("a finished run says how long it took", () => {
  const run = (minutes) => ({ started: "2026-12-26T09:00:00Z", events: [{ at: new Date(Date.parse("2026-12-26T09:00:00Z") + minutes * 60_000).toISOString(), state: "succeeded" }] });
  assert.deepEqual([0, 1, 59, 60, 300, 4320].map(minutes => timeTaken(run(minutes))),
    ["less than a minute", "1 minute", "59 minutes", "1 hour", "5 hours", "3 days"]);
  assert.equal(timeTaken({}), undefined);
});

test("what an action says it made is shown as links and plain text", () => {
  const run = { outputs: {
    links: [{ title: "Repository", url: "https://forge.example.test/acme/shop", icon: "github" }, { url: "http://ci.example.test/" },
      { title: "Entity", url: "component:default/shop" }, { title: "Bad", url: "javascript:alert(1)" }, { title: "Nothing" }, null, "x"],
    text: [{ title: "Next steps", content: "Run <b>make</b>\nthen push" }, { content: "Hello" }, { title: "Empty" }],
    external: { url: "https://forge.example.test/acme/shop" }, commit: "abc" } };
  assert.deepEqual(runOutputs(run), {
    links: [{ href: "https://forge.example.test/acme/shop", label: "Repository" }, { href: "http://ci.example.test/", label: "http://ci.example.test/" }],
    texts: [{ title: "Entity", content: "component:default/shop" }, { title: "Bad", content: "javascript:alert(1)" },
      { title: "Next steps", content: "Run <b>make</b>\nthen push" }, { title: "Note", content: "Hello" }],
  });
  assert.deepEqual(runOutputs({ outputs: {}, child: run }), runOutputs(run), "a run of another portal says it through its parent");
  assert.deepEqual(externalLinks(run), [], "the action's own words for an address replace ours");
  assert.deepEqual(Object.keys(otherOutputs(run.outputs)), ["external", "commit"]);
  assert.deepEqual(otherOutputs({ text: "one line", links: 3 }), { text: "one line", links: 3 });
  assert.deepEqual(runOutputs({ outputs: { links: "x", text: { a: 1 } } }), { links: [], texts: [] });
  assert.deepEqual(runOutputs(undefined), { links: [], texts: [] });
});
