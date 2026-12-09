import assert from "node:assert/strict";

const entity = "service:checkout";
const longName = "checkout".repeat(16);
const longEntity = "service:" + longName;
const rubricId = "rubric:commerce/recovery";
const pinned = "a".repeat(64);
const historical = "b".repeat(64);
const current = "assessment:recovery/service:checkout";
const past = "assessment:recovery/service:orders";
const legacy = "assessment:recovery/service:search";
const review = "assessment:assessment-quality/" + current;
const run = {
  entity, rubric: "recovery", rubricHash: pinned, verdict: "pass", assessorName: "Casey",
  at: "2026-12-01", path: "assessments/checkout.yaml", cited: ["runbooks/recovery.md", "drills/2026.log"],
  reasons: ["pass restore: Recovery drill completed."],
};
const measured = check => ({ level: "bronze", basis: "measured", check });
const child = {
  portal: "Commerce", snapshot: 27, catalog: { Service: [entity, longEntity], Assessment: [current, past, legacy, review] },
  sharedStandards: { delivery: { title: "Delivery standard", version: "2.1.0", role: "adopter", fingerprint: "sha256:" + pinned, scorecards: ["ci"] } },
  scorecards: {
    ci: { title: "Delivery checks", kind: "Service", owner: "group:ci-platform", levels: ["bronze"], rules: {
      "pipeline-time": { ...measured("entity.minutes <= 10"), unit: "min" },
      "job-failures": measured("entity.failedJobs == 0"),
      "deployment-proof": measured("entity.signed"),
      "approved-exception": measured("entity.reviewed"),
    } },
    coverage: { title: "Run coverage", kind: "Service", levels: ["bronze"], rules: { observed: measured("entity.observed") } },
  },
  scores: {
    ci: { [entity]: {
      level: "none", rules: { "pipeline-time": "fail", "job-failures": "unknown", "deployment-proof": "pass", "approved-exception": "waived" },
      values: { "pipeline-time": 14, "job-failures": { redacted: true } },
      evidence: { "pipeline-time": ["run 172 took 14 min", "run 171 took 13 min"], "job-failures": ["Failure-rate data unavailable"] },
    } },
    coverage: { [longEntity]: { level: "none", rules: { observed: "unknown" } } },
  },
  entities: {
    [entity]: { fields: { title: "Checkout" } },
    [current]: { fields: { ...run, reviewState: "stale", selfReviewed: true } },
    [past]: { fields: { ...run, entity: "service:orders", rubricHash: historical, path: "", cited: [] } },
    [legacy]: { fields: { ...run, entity: "service:search", rubricHash: undefined } },
    [review]: { fields: { ...run, entity: current, rubric: "assessment-quality" } },
  },
  rubrics: { [rubricId]: { name: "recovery", kind: "Service", rubricHash: pinned, criteria: [{ name: "restore", question: "Can this service recover?" }] } },
};
const report = {
  portal: "Engineering", viewerMethod: "guest", snapshot: 99, catalog: {}, scorecards: {}, scores: {},
  children: [{ key: "commerce", title: "Commerce", report: child }],
};
const remote = id => encodeURIComponent("@commerce/" + id);

export async function checkJudgmentProvenance(browser, origin) {
  for (const width of [1280, 390]) {
    const page = await browser.newPage({ viewport: { width, height: 844 }, hasTouch: width === 390 });
    page.setDefaultTimeout(10_000);
    try {
      await page.route(url => url.pathname === "/v1/views/home", route => route.fulfill({ json: report }));
      const go = route => page.goto(new URL("#" + route, origin).href);
      await go("scorecard/" + remote("ci"));
      const row = page.locator("details.ent");
      await row.locator(":scope > summary").click();
      const trigger = row.getByRole("button", { name: "Trace provenance for Pipeline time" });
      if (width === 390) await trigger.tap();
      else await trigger.press("Enter");

      const dialog = page.getByRole("dialog", { name: "Pipeline time" });
      await dialog.getByText("14 min", { exact: true }).waitFor();
      await dialog.getByText("Version 2.1.0", { exact: true }).waitFor();
      await dialog.getByText("Published by Commerce. Displayed in Engineering. Snapshot 27", { exact: true }).waitFor();
      assert.deepEqual(await dialog.locator("button[data-node]").evaluateAll(nodes => nodes.map(node => node.dataset.node)),
        ["source-0", "source-1", "definition", "operation", "result"]);
      await dialog.getByRole("button", { name: /Recorded evidence.*run 172.*View 2 references/ }).click();
      await dialog.getByText("run 171 took 13 min", { exact: true }).waitFor();
      assert.equal(await dialog.evaluate(node => node.scrollWidth <= node.clientWidth), true);
      if (width === 390) await dialog.getByRole("button", { name: "Close", exact: true }).tap();
      else await page.keyboard.press("Escape");
      await dialog.waitFor({ state: "hidden" });
      assert(await trigger.evaluate(node => node === document.activeElement));

      await row.getByRole("button", { name: "Trace provenance for Job failures" }).click();
      const unknown = page.getByRole("dialog", { name: "Job failures" });
      await unknown.getByText("Failure-rate data unavailable", { exact: true }).waitFor();
      assert.equal(await unknown.getByRole("group", { name: "Recorded evidence" }).count(), 0);
      await unknown.getByRole("button", { name: "Close", exact: true }).click();
      await row.getByRole("button", { name: "Trace provenance for Deployment proof" }).click();
      const pass = page.getByRole("dialog", { name: "Deployment proof" });
      await pass.getByRole("button", { name: "Displayed result Pass" }).waitFor();
      await pass.getByRole("button", { name: "Close", exact: true }).click();
      await row.getByRole("button", { name: "Trace provenance for Approved exception" }).click();
      const waived = page.getByRole("dialog", { name: "Approved exception" });
      await waived.getByText(/An active waiver changed the recorded outcome/).waitFor();
      await waived.getByRole("button", { name: "Displayed result Waived" }).waitFor();
      await waived.getByRole("button", { name: "Close", exact: true }).click();

      await go("rule/" + remote("ci") + "/job-failures");
      await page.getByRole("heading", { name: "Checks that did not run" }).waitFor();
      await page.getByRole("button", { name: "Trace provenance for Job failures · checkout" }).click();
      const unrunPageTrace = page.getByRole("dialog", { name: "Job failures · checkout" });
      await unrunPageTrace.getByText("Failure-rate data unavailable", { exact: true }).waitFor();
      await unrunPageTrace.getByRole("button", { name: "Close", exact: true }).click();

      await go("assessment/" + remote(current));
      const assessment = page.getByRole("button", { name: "Trace provenance for Assessment verdict" });
      await assessment.press("Space");
      const verdict = page.getByRole("dialog", { name: "Assessment verdict" });
      await verdict.getByRole("button", { name: /Evaluation Casey Dec 1, 2026/ }).waitFor();
      await verdict.getByRole("button", { name: /Assessment record.*assessments\/checkout.yaml/ }).waitFor();
      await verdict.getByRole("button", { name: /Cited evidence.*runbooks\/recovery.md/ }).click();
      await verdict.getByText("drills/2026.log", { exact: true }).waitFor();
      await verdict.getByRole("button", { name: /Definition source Recovery rubric Revision aaaaaaaaaaaa/ }).click();
      assert.equal(await verdict.getByRole("link", { name: "View rubric definition" }).getAttribute("href"), "#rubric/" + remote(rubricId));
      await verdict.getByRole("button", { name: "Close", exact: true }).click();
      await verdict.waitFor({ state: "hidden" });
      assert(await assessment.evaluate(node => node === document.activeElement));

      await go("assessment/" + remote(past));
      await page.getByRole("heading", { name: "Current rubric", exact: true }).waitFor();
      assert.equal(await page.getByText("Can this service recover?", { exact: true }).count(), 0);
      await assessment.click();
      await verdict.getByText("The publication includes no record path, citations, or evidence links.", { exact: true }).waitFor();
      await verdict.getByRole("button", { name: /Definition source Recovery rubric Revision bbbbbbbbbbbb/ }).click();
      await verdict.getByText("The current rubric has a different revision.", { exact: true }).waitFor();
      await verdict.getByRole("link", { name: "View current rubric" }).waitFor();
      assert.equal(await verdict.getByRole("link", { name: "View rubric definition" }).count(), 0);
      await verdict.getByRole("button", { name: "Close", exact: true }).click();

      await go("assessment/" + remote(legacy));
      await assessment.click();
      await verdict.getByText("Recorded rubric revision unavailable.", { exact: true }).waitFor();
      await verdict.getByRole("button", { name: "Close", exact: true }).click();

      await go("assessment/" + remote(review));
      await page.getByRole("button", { name: "Trace provenance for Review verdict" }).click();
      const reviewTrace = page.getByRole("dialog", { name: "Review verdict" });
      await reviewTrace.getByRole("button", { name: /Displayed result Pass Stale · same assessor/ }).waitFor();
      await reviewTrace.getByRole("button", { name: "Close", exact: true }).click();

      if (width === 390) {
        await go("rule/" + remote("coverage") + "/observed");
        await page.getByRole("button", { name: "Trace provenance for Observed · " + longName }).tap();
        const longTrace = page.getByRole("dialog", { name: "Observed · " + longName });
        await longTrace.getByRole("button", { name: "Close", exact: true }).waitFor();
        assert(await longTrace.evaluate(node => node.scrollWidth <= node.clientWidth));
      }
    } finally {
      await page.close();
    }
  }
}
