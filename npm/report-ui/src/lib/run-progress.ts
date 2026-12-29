import { safeWebHref } from "@seikika/ui/entity";

/** One change of a run's state, as the server recorded it. */
export interface RunEvent { at: string; state: string; by?: string; note?: string }
/** What an executor reported. A run handed to another portal holds that portal's run as `child`. */
export interface Execution {
  id?: unknown;
  outputs?: Record<string, unknown> & { review?: { url?: unknown } | null; external?: { url?: unknown } | null };
  child?: Execution | null;
}
/** As much of a run as a reader needs to follow it. */
export interface FollowedRun extends Execution {
  id: string;
  state: string;
  error?: string;
  pending_approvers?: string[];
  events?: RunEvent[];
}

const RUNNING = ["previewed", "confirmed", "approved", "dispatched", "running"];
const CHECKING = ["executor_succeeded", "verifying"];
/** States that move on without the reader. */
export const activeStates = new Set([...RUNNING, ...CHECKING, "awaiting_approval", "proposed"]);

const record = (value: unknown) => value && typeof value === "object" ? value as Record<string, unknown> : {};
const text = (value: unknown) => typeof value === "string" ? value.trim() : "";
const list = (value: unknown) => Array.isArray(value) ? value.map(record) : [];

/**
 * What an action says it made: `outputs.links: [{title, url}]` and `outputs.text: [{title, content}]`.
 * Only a web address becomes a link. Any other address is shown as the text it is.
 */
export function runOutputs(run: Execution | null | undefined) {
  const links = new Map<string, string>();
  const texts: { title: string; content: string }[] = [];
  for (let execution = run; execution; execution = execution.child) {
    for (const { title, url } of list(execution.outputs?.links)) {
      const href = safeWebHref(url);
      if (href) { if (!links.has(href)) links.set(href, text(title) || href); }
      else if (text(url)) texts.push({ title: text(title) || "Link", content: text(url) });
    }
    for (const { title, content } of list(execution.outputs?.text)) {
      if (text(content)) texts.push({ title: text(title) || "Note", content: text(content) });
    }
  }
  return { links: [...links].map(([href, label]) => ({ href, label })), texts };
}

/** The outputs that `runOutputs` does not show. */
export function otherOutputs(outputs: Execution["outputs"]): Record<string, unknown> {
  return Object.fromEntries(Object.entries(outputs ?? {}).filter(([name, value]) => !(["links", "text"].includes(name) && Array.isArray(value))));
}

/** Where the work and its result can be seen outside the portal, nearest first and each address once. An address that the action names itself is left to its own words. */
export function externalLinks(run: Execution | null | undefined) {
  const links = new Map<string, string>();
  const named = new Set(runOutputs(run).links.map(link => link.href));
  for (let execution = run; execution; execution = execution.child) {
    const outputs = execution.outputs;
    for (const [label, value] of [
      ["Open change proposal", outputs?.review?.url],
      ["Open workflow run", outputs?.workflow_run],
      ["Open pipeline", outputs?.pipeline],
      ["Open result in source system", outputs?.external?.url],
    ] as const) {
      const href = safeWebHref(value);
      if (href && !named.has(href) && !links.has(href)) links.set(href, label);
    }
  }
  return [...links].map(([href, label]) => ({ href, label }));
}

/** How long a finished run took from the request to its result, as a person would say it. */
export function timeTaken(run: { started?: string; events?: RunEvent[] }): string | undefined {
  const from = Date.parse(run.started ?? run.events?.[0]?.at ?? "");
  const minutes = Math.round((Date.parse(run.events?.at(-1)?.at ?? "") - from) / 60_000);
  if (!Number.isFinite(minutes) || minutes < 0) return;
  if (minutes < 1) return "less than a minute";
  const [count, unit] = minutes < 60 ? [minutes, "minute"] : minutes < 2880 ? [Math.round(minutes / 60), "hour"] : [Math.round(minutes / 1440), "day"];
  return `${count} ${unit}${count === 1 ? "" : "s"}`;
}

export type StepState = "done" | "current" | "todo" | "stopped";
export interface ProgressStep { id: "sent" | "approval" | "change" | "check"; label: string; state: StepState; detail?: string }

const HEADINGS: Record<string, string> = {
  awaiting_approval: "Waiting for approval", proposed: "Waiting for a review of the change", executor_succeeded: "Checking the result", verifying: "Checking the result",
  succeeded: "Done", unverified: "Finished, but not confirmed", timed_out: "No result in time", failed: "It failed", rejected: "Not approved", cancelled: "Cancelled",
};
/** Where the request stands, in a few words. */
export const progressHeading = (state: string) => HEADINGS[state] ?? "In progress";

/** The way from a request to its checked result, and how far this run has come. `people` names the approvers. */
export function progressSteps(run: FollowedRun, people: (ids: string[]) => string): ProgressStep[] {
  const events = run.events ?? [];
  const happened = (...states: string[]) => events.filter(event => states.includes(event.state)).at(-1);
  const { state } = run;
  const waiting = state === "awaiting_approval";
  const approved = happened("approved");
  const started = happened("dispatched", "running", "proposed", ...CHECKING);
  const ended = !activeStates.has(state);
  const steps: ProgressStep[] = [{ id: "sent", label: "Request sent", state: "done" }];

  // A run that never waited needed nobody's approval, and a step for it would only raise questions.
  if (waiting || approved || happened("awaiting_approval") || state === "rejected") {
    const refused = state === "rejected" ? happened("rejected") : undefined;
    const withdrawn = state === "cancelled" && !approved && !started;
    steps.push({ id: "approval", label: "Approval", state: waiting ? "current" : state === "rejected" || withdrawn ? "stopped" : "done",
      detail: waiting ? (run.pending_approvers?.length ? "Waiting for " + people(run.pending_approvers) + ". Nothing has changed yet." : "Nothing has changed yet.")
        : refused ? ["Refused" + (refused.by ? " by " + people([refused.by]) : "") + ".", refused.note].filter(Boolean).join(" ")
          : withdrawn ? "Withdrawn before anybody approved it. Nothing has changed."
            : approved?.by ? "Approved by " + people([approved.by]) + "." : undefined });
  }
  const over = steps.some(step => step.state === "stopped");
  const checked = CHECKING.includes(state) || Boolean(happened(...CHECKING)) || state === "succeeded" || state === "unverified";
  const broke = ended && !checked && !over;
  steps.push({ id: "change", label: state === "proposed" ? "Change proposed" : "Make the change",
    state: over || waiting ? "todo" : checked ? "done" : broke ? "stopped" : "current",
    detail: broke ? run.error ?? (state === "cancelled" ? "Cancelled here. Work that had already started elsewhere can continue." : state === "timed_out" ? "The portal stopped waiting. The work may still finish." : undefined)
      : state === "proposed" ? "It takes effect when somebody reviews and merges it." : undefined });
  steps.push({ id: "check", label: "Check the result",
    state: state === "succeeded" ? "done" : CHECKING.includes(state) ? "current" : checked && ended ? "stopped" : "todo",
    detail: state === "succeeded" ? "The portal saw the result for itself."
      : CHECKING.includes(state) ? "The work is done. The portal is looking for the result."
        : checked && ended ? run.error ?? (happened("unverified")?.note ? "The portal could not confirm the result: " + happened("unverified")!.note + "." : "The portal could not confirm the result.") : undefined });
  return steps;
}
