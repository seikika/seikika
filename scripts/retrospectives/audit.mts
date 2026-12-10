// Apply the pilot's time window to the ordinary Seikika report and lifecycle results.
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { portal } from "./github.mts";

function seikika(args: string[], allowed = [0]) {
  const run = spawnSync("seikika", args, { encoding: "utf8" });
  if (run.error) throw run.error;
  if (!allowed.includes(run.status ?? -1)) throw Error(run.stderr + run.stdout);
  return run.stdout;
}

function day(value: string) {
  if (typeof value !== "string" || !/^\d{4}-\d{2}-\d{2}(T|$)/.test(value))
    throw Error("Invalid date: " + value);
  const date = new Date(value).toISOString().slice(0, 10);
  if (value.length === 10 && value !== date)
    throw Error("Invalid date: " + value);
  return date;
}

export function audit(today = new Date().toISOString().slice(0, 10)) {
  const temporary = mkdtempSync(join(tmpdir(), "release-retrospective-"));
  try {
    const verdict = join(temporary, "verdict.json");
    seikika(
      [
        "report",
        portal,
        "--baseline",
        join(temporary, "baseline.json"),
        "--update",
        "--verdict",
        verdict,
      ],
      [0, 1],
    );
    const report = JSON.parse(readFileSync(verdict, "utf8"));
    if (
      report.result !== "pass" ||
      report.coverage?.["release-retrospective"]?.status !== "complete"
    )
      throw Error(
        "Incomplete release inventory: " + JSON.stringify(report.coverage),
      );
    const plan = JSON.parse(
      seikika(
        [
          "lifecycle",
          "plan",
          "--at",
          "audit",
          "--portal",
          portal,
          "-o",
          "json",
        ],
        [0, 1],
      ),
    );
    if (
      plan.missingScopes.length ||
      plan.checks.some((c: { blocked: boolean }) => c.blocked)
    )
      throw Error("Release metadata incomplete: " + JSON.stringify(plan));
    const assessments = JSON.parse(
      seikika([
        "assess",
        "check",
        portal,
        "--rubric",
        "release-learning",
        "-o",
        "json",
      ]),
    );
    const status = assessments.rubrics["release-learning"] as {
      entity: string;
      at?: string;
    }[];
    const observations = readFileSync(join(portal, "attempts.ndjson"), "utf8")
      .trim()
      .split("\n")
      .map((line) => JSON.parse(line).data);
    let overdue = false;
    let onTime = 0;
    for (const attempt of observations) {
      const id = "release:" + attempt.id;
      const judgments = plan.obligations.filter(
        (row: { entity: string }) => row.entity === id,
      );
      const review = status.find((row) => row.entity === id);
      if (!judgments.length || !review)
        throw Error("No retrospective rubric evaluated for " + id);
      const complete = judgments.every(
        (row: { blocked: boolean }) => !row.blocked,
      );
      const due = day(attempt.dueDate);
      let state: string;
      if (complete) {
        const recorded = day(review.at!);
        if (
          recorded < day(attempt.delivery.observedFinish ?? attempt.mergedAt) ||
          recorded > today
        )
          throw Error("Review date outside release history for " + id);
        state = recorded <= due ? "reviewed on time" : "reviewed late";
        if (recorded <= due) onTime++;
      } else {
        state = today > due ? "overdue" : "due";
        overdue ||= state === "overdue";
      }
      const delivery = attempt.delivery;
      const elapsed = (value: number | null) =>
        value === null ? "unknown" : value + " min";
      const measurements =
        " | candidate " +
        delivery.candidateMinutes +
        " min" +
        (delivery.lanes
          ? " | verified distribution " + elapsed(delivery.distributionMinutes) +
            (delivery.lanes.portable && delivery.lanes.npm
              ? " | npm verified " + elapsed(delivery.npmMinutes) : "") +
            (delivery.lanes.portable ? " | Stable docs " + elapsed(delivery.docsMinutes) : "")
          : " | observed publication " + elapsed(delivery.observedPublicationMinutes)) +
        " | observed reruns " +
        delivery.reruns;
      const open = judgments
        .filter((row: { blocked: boolean }) => row.blocked)
        .map((row: { criterion: string }) => row.criterion);
      console.log(
        id +
          " | " +
          state +
          " | due " +
          due +
          " | " +
          attempt.owner +
          " | " +
          attempt.source +
          measurements +
          (open.length ? " | " + open.join(", ") : ""),
      );
    }
    console.log(
      "Reviewed on time: " +
        onTime +
        "/" +
        observations.length +
        " enrolled attempts.",
    );
    return overdue ? 1 : 0;
  } finally {
    rmSync(temporary, { recursive: true, force: true });
  }
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(process.argv[1]).href
) {
  process.exitCode = audit();
}
