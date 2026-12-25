// A live operational read. Never rewrite the release archive, even on a retry.
import { pathToFileURL } from "node:url";
import { deliveryEvidence, live, pages, requiredInstalls } from "./github.mts";
import type { Job } from "./github.mts";

// Reconcile only a failed tag push. Never change the failed run or its archive.
// The only authority here is read access to the repository and Actions.
type Snapshot = ReturnType<typeof live>;
export function recoveredTag(sha: string, snapshot: Snapshot, jobs: Map<number, Job[]>, read = pages) {
  const select = (name: string) => snapshot.runs.filter(r => r.workflow === ".github/workflows/" + name + ".yml");
  const publish = select("publish-crates");
  const releases = select("release");
  if (!snapshot.lanes?.portable || publish.length !== 1 || releases.length !== 1 ||
      publish[0].conclusion !== "failure" || releases[0].conclusion !== "success" ||
      !releases[0].verifiedAt || releases[0].sourceRun) return;
  const details = jobs.get(Number(publish[0].url.split("/").at(-1))) ?? [];
  const one = (name: string) => {
    const matches = details.filter(job => job.name === name);
    return matches.length === 1 ? matches[0] : undefined;
  };
  const tagJob = one("release-tag");
  if (tagJob?.conclusion !== "failure" || !tagJob.completed_at ||
      !["prepare", "gate", "package", "publish", "image-rehearsal / image rehearsal",
        "registry-smoke / version", ...requiredInstalls(details)].every(name => one(name)?.conclusion === "success") ||
      details.some(j => j !== tagJob && !["skipped", "success"].includes(j.conclusion ?? ""))) return;
  const steps = tagJob.steps ?? [];
  if (!steps.some(s => s.name === "Match the published crate checksums before tagging" && s.conclusion === "success") ||
      !steps.some(s => s.name === "Tag the reviewed commit and start cargo-dist" && s.conclusion === "failure")) return;

  const [file] = read("contents/Cargo.toml?ref=" + sha);
  const workspace = Buffer.from(file.content, "base64").toString().split(/^\[workspace\.package\]\s*$/m)[1]?.split(/^\[/m)[0];
  const version = workspace?.match(/^version = "(\d+\.\d+\.\d+)"$/m)?.[1];
  if (!version) return;
  const tag = "v" + version;
  const [ref] = read("git/ref/tags/" + tag);
  const [runs] = read("actions/workflows/release.yml/runs?branch=" + tag + "&per_page=100");
  const run = runs.workflow_runs?.[0];
  if (ref.ref !== "refs/tags/" + tag || ref.object?.type !== "commit" || ref.object.sha !== sha ||
      runs.total_count !== 1 || runs.workflow_runs.length !== 1 || run.event !== "push" ||
      run.head_sha !== sha || run.head_branch !== tag || run.html_url !== releases[0].url ||
      run.conclusion !== "success" || !(run.created_at >= tagJob.completed_at)) return;
  const [release] = read("releases/tags/" + tag);
  if (release.tag_name !== tag || release.draft !== false || release.prerelease !== false || !release.published_at) return;
  return { tag, revision: sha, distribution: run.html_url, verifiedAt: releases[0].verifiedAt };
}

export function status(snapshot: Snapshot, jobs: Map<number, Job[]>, recovery?: ReturnType<typeof recoveredTag>) {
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
    const handoff = name === "publish-crates" ? recovery : undefined;
    const state = handoff ? "verified" : run.status !== "completed" ? run.status :
      run.conclusion !== "success" ? run.conclusion :
      run.verifiedAt && linked ? "verified" : "unconfirmed";
    return { name, state, run: run.url, attempt: run.attempt, checks, recovery: handoff,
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
    ? row.recovery?.verifiedAt ?? runs.find(run => run.url === row.run)?.verifiedAt : null));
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
  const delivery = status(snapshot, jobs, recoveredTag(pr.merge_commit_sha, snapshot, jobs));
  const demo = process.argv[3] ? await guest(process.argv[3]).catch(() => ({ state: "unavailable" }))
    : { state: "unobserved" };
  console.log(JSON.stringify({ revision: pr.merge_commit_sha, asOf: new Date().toISOString(),
    delivery, timing, goals: goals(pr.merged_at, delivery, jobs, runs), history: runs, demo }, null, 2));
  if ((process.argv[3] && demo.state !== "verified") || !delivery.length || delivery.some(lane => lane.state !== "verified")) process.exitCode = 1;
}
