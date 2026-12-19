// A live operational read. Never rewrite the release archive, even on a retry.
import { pathToFileURL } from "node:url";
import { deliveryEvidence, live, pages, requiredInstalls } from "./github.mts";
import type { Job } from "./github.mts";

export function status(snapshot: ReturnType<typeof live>, jobs: Map<number, Job[]>) {
  const { runs, lanes } = snapshot;
  const expected = [
    ...(lanes.portable ? ["publish-crates", "release", "pages"] : []),
    ...(lanes.npm ? ["publish-npm"] : []),
    ...(lanes.python ? ["publish-pypi"] : []),
  ];
  const release = runs.filter(r => r.workflow.endsWith("/release.yml")).at(-1);
  return expected.map(name => {
    const run = runs.filter(r => r.workflow === ".github/workflows/" + name + ".yml").at(-1);
    if (!run) return { name, state: "unobserved" };
    const details = jobs.get(Number(run.url.split("/").at(-1))) ?? [];
    const checks = name === "publish-crates"
      ? requiredInstalls(details).map(check => {
          const matches = details.filter(j => j.name === check);
          return { check, conclusion: matches.length === 1 ? matches[0].conclusion : "unconfirmed" };
        }) : undefined;
    const linked = name !== "pages" ||
      (release?.url.endsWith("/" + run.sourceRun) && release.installerVerifiedAt &&
        run.verifiedAt && run.verifiedAt >= release.installerVerifiedAt);
    const state = run.status !== "completed" ? run.status :
      run.conclusion !== "success" ? run.conclusion :
      run.verifiedAt && linked ? "verified" : "unconfirmed";
    return { name, state, run: run.url, attempt: run.attempt, checks,
      pendingOrFailed: details.filter(j => !["success", "skipped"].includes(j.conclusion ?? ""))
        .map(j => ({ name: j.name, conclusion: j.conclusion })) };
  });
}

// Measure the last selected registry upload separately from consumer verification.
// Use exact timestamps here. A displayed 30 minutes can hide a late finish.
export function goals(merged: string, delivery: ReturnType<typeof status>, jobs: Map<number, Job[]>,
  runs: ReturnType<typeof live>["runs"]) {
  const registries = delivery.filter(row => row.name.startsWith("publish-"));
  const seconds = (at?: string | null) => at ? (Date.parse(at) - Date.parse(merged)) / 1000 : NaN;
  function result(values: number[], minutes: number) {
    const elapsed = values.length && values.every(v => Number.isFinite(v) && v >= 0)
      ? Math.max(...values) : null;
    return { minutes, elapsedSeconds: elapsed,
      state: elapsed === null ? "unconfirmed" : elapsed <= minutes * 60 ? "met" : "missed" };
  }
  const packages = registries.map(row => {
    const records = jobs.get(Number(row.run?.split("/").at(-1))) ?? [];
    const publish = records.filter(job => job.name === "publish");
    return seconds(publish.length === 1 && publish[0].conclusion === "success" ? publish[0].completed_at : null);
  });
  const verified = delivery.map(row => seconds(row.state === "verified"
    ? runs.find(run => run.url === row.run)?.verifiedAt : null));
  return {
    packages: result(packages, 30),
    verified: result(verified, 45),
    reruns: runs.reduce((count, run) => count + run.attempt - 1, 0),
    // A normal linked Pages dispatch is automatic. A green run cannot prove
    // there were no human repairs or additional environment approvals.
    interventions: "verify in retrospective", approvals: "verify in retrospective",
  };
}

// This is a separate live observation. The policy digest alone cannot identify an image.
export async function guest(expected: string, request = fetch) {
  if (!/^[a-f0-9]{12}$/.test(expected)) throw Error("Expected a 12-digit policy digest");
  const start = Date.now();
  const response = await request("https://demo.seikika.com/v1/views/home?public_catalog=true", {
    redirect: "error", cache: "no-store", signal: AbortSignal.timeout(45000),
  });
  if (!response.ok) return { state: "unavailable", http: response.status };
  const report = await response.json();
  const child = Array.isArray(report.children) && report.children.find(
    (entry: { key: string }) => entry.key === "seikika/seikika");
  const valid = report.viewerMethod === "guest" && /^\d+\.[a-f0-9]{12}$/.test(report.snapshot) &&
    report.snapshot.endsWith("." + expected) && !child?.error && Object.keys(child?.report?.scorecards ?? {}).length > 0;
  return { state: valid ? "verified" : "unconfirmed", snapshot: report.snapshot, elapsedMs: Date.now() - start };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const number = process.argv[2];
  if (!/^[1-9]\d*$/.test(number)) throw Error("Pass a merged version PR number");
  const [pr] = pages("pulls/" + number);
  const jobs = new Map<number, Job[]>();
  const snapshot = live(pr, undefined, (id, rows) => jobs.set(id, rows));
  const { runs, ...timing } = deliveryEvidence(pr, snapshot);
  const delivery = status(snapshot, jobs);
  const demo = process.argv[3] ? await guest(process.argv[3]).catch(() => ({ state: "unavailable" }))
    : { state: "unobserved" };
  console.log(JSON.stringify({ revision: pr.merge_commit_sha, asOf: new Date().toISOString(),
    delivery, timing, goals: goals(pr.merged_at, delivery, jobs, runs), history: runs, demo }, null, 2));
  if ((process.argv[3] && demo.state !== "verified") || !delivery.length || delivery.some(lane => lane.state !== "verified")) process.exitCode = 1;
}
