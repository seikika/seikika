// The release operator writes one account. The independent reader decides whether
// the account covers the authorized attempt. A failed delivery can be well reviewed.
import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { edition, verify } from "../../openclausespec/independent/verifier.mjs";
import { dueDate, portal } from "./github.mts";

const clause = readFileSync(new URL("../../verification/standards/release-learning.yaml", import.meta.url));
const evidence = "https://seikika.com/evidence/release/v1";
export const policy = edition(clause);
type Attempt = ReturnType<typeof import("./github.mts").collect>[number]["data"];
type Account = ReturnType<typeof request>;

function day(value: string) {
  if (typeof value !== "string" || !/^\d{4}-\d{2}-\d{2}(T|$)/.test(value) ||
      new Date(value).toISOString().slice(0, 10) !== value.slice(0, 10))
    throw Error("Invalid date: " + value);
  return value.slice(0, 10);
}

export function request(attempt: Attempt) {
  const { hash, ...observed } = attempt;
  const observation = createHash("sha256").update(JSON.stringify(observed)).digest("hex");
  if (hash !== observation.slice(0, 12)) throw Error("Changed observation: " + observed.id);
  return {
    release: attempt.id, revision: attempt.revision, observation, clause: policy,
    reviewer: "", reviewed: "", source: attempt.source, intervention: "", action: "", prior: "",
  };
}

const nonblank = (value: unknown) => typeof value === "string" && value.trim().length > 0;

function assess(attempt: Attempt, today: string, account?: Account) {
  const expected = request(attempt);
  const { delivery, mergedAt, owner, source, revision } = attempt;
  const end = delivery.observedFinish ?? mergedAt;
  const due = day(attempt.dueDate);
  if (due !== dueDate(end) || !nonblank(owner) || !nonblank(source) || !/^[a-f0-9]{40}$/.test(revision))
    throw Error("Release metadata incomplete: " + attempt.id);
  const bound = account && account.release === attempt.id && account.source === source &&
    account.revision === revision && account.observation === expected.observation &&
    account.clause === policy;
  const recorded = bound && account.reviewed ? day(account.reviewed) : undefined;
  if (recorded && (recorded !== account.reviewed || recorded < day(end) || recorded > today))
    throw Error("Review date outside release history for " + attempt.id);
  const facts = {
    accountable: Boolean(recorded && nonblank(account?.reviewer)),
    intervention: nonblank(account?.intervention),
    next_release: nonblank(account?.action),
    prior_learning: nonblank(account?.prior),
    unaccounted_attempts: 0, // exact roster reconciliation runs before assessment
    release_records_complete: delivery.runs.length > 0 && delivery.runs.every(run => run.status === "completed"),
  };
  const decision = verify({ clause, evidence, facts: JSON.stringify(facts), subject_matches: Boolean(bound) });
  if (decision === "invalid-clause") throw Error("Invalid release learning clause");
  const status = decision === "pass" && recorded
    ? (recorded <= due ? "reviewed on time" : "reviewed late")
    : (today > due ? "overdue" : "due");
  return { id: attempt.id, owner, source, revision, due, status, decision, facts, delivery,
    clause: policy, observation: expected.observation, evidence, account: bound ? account : null };
}

function inventory() {
  const { subjects } = JSON.parse(readFileSync(join(portal, "roster.json"), "utf8"));
  const ids = new Set<string>(subjects);
  if (!Array.isArray(subjects) || !ids.size || ids.size !== subjects.length ||
      !subjects.every(id => /^release:seikika\/seikika\/[1-9]\d*$/.test(id)))
    throw Error("Invalid release inventory");
  const attempts: Attempt[] = readFileSync(join(portal, "attempts.ndjson"), "utf8").trim().split("\n").map(line => {
    const row = JSON.parse(line);
    if (row.type !== "record" || row.kind !== "attempt" || row.externalId !== "release:" + row.data.id ||
        !ids.delete(row.externalId)) throw Error("Unexpected or duplicate release " + row.externalId);
    return row.data;
  });
  if (ids.size) throw Error("missing " + [...ids].join(", "));
  const directory = join(portal, "reviews");
  if (existsSync(directory)) {
    const files = new Set(subjects.map((id: string) => id.split("/").at(-1) + ".json"));
    for (const file of readdirSync(directory))
      if (!files.has(file)) throw Error("Unenrolled review " + file);
  }
  return attempts;
}

const elapsed = (value?: number | null) => value == null ? "unknown" : value + " min";

export function audit(today = new Date().toISOString().slice(0, 10), json = false, ledger?: string) {
  const pending: Account[] = [];
  const rows = inventory().map(attempt => {
    const path = join(portal, "reviews", attempt.id.split("/").at(-1) + ".json");
    if (ledger && !existsSync(path)) pending.push(request(attempt));
    return assess(attempt, day(today), existsSync(path) ? JSON.parse(readFileSync(path, "utf8")) : undefined);
  });
  const onTime = rows.filter(r => r.status === "reviewed on time").length;
  if (ledger) writeFileSync(ledger, JSON.stringify({ rows, onTime, pending }, null, 2) + "\n");
  if (json) console.log(JSON.stringify({ rows, onTime }, null, 2));
  else {
    for (const { id, owner, source, due, status, decision, delivery: d } of rows) {
      const lanes = d.lanes
        ? ["verified distribution " + elapsed(d.distributionMinutes),
           ...(d.lanes.portable && d.lanes.npm ? ["npm verified " + elapsed(d.npmMinutes)] : []),
           ...(d.lanes.python ? ["PyPI verified " + elapsed(d.pythonMinutes)] : []),
           ...(d.lanes.portable ? ["Stable docs " + elapsed(d.docsMinutes)] : [])]
        : ["observed publication " + elapsed(d.observedPublicationMinutes)];
      console.log(["release:" + id, status, "due " + due, owner, source, "candidate " + elapsed(d.candidateMinutes),
        ...lanes, "observed reruns " + d.reruns, "release-learning " + decision].join(" | "));
    }
    console.log("Reviewed on time: " + onTime + "/" + rows.length + " enrolled attempts.");
  }
  return rows.some(r => r.status === "overdue") ? 1 : 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [option, number] = process.argv.slice(2);
  if (option === "--request") {
    const attempt = inventory().find(item => item.id === "seikika/seikika/" + number);
    if (!attempt) throw Error("Unknown release");
    console.log(JSON.stringify(request(attempt), null, 2));
  } else {
    if (option && option !== "--json" && !(option === "--ledger" && number))
      throw Error("Expected --request NUMBER, --ledger FILE or --json");
    process.exitCode = audit(undefined, option === "--json", option === "--ledger" ? number : undefined);
  }
}
