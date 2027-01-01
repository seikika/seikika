<script setup lang="ts">
/**
 * Check previous requests before starting a similar operation.
 * @pageId actions.runs
 * @audience operator
 * @task find-request
 * @alternative actions - The action picker describes available operations.
 */
/**
 * Inspect a specific request, its approval state and verification evidence.
 * @pageId actions.run
 * @audience approver
 * @task verify-request
 * @alternative actions.runs - The history lists requests across operations.
 */
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { actionRunHref, type ActionRequest } from "./action-request";
import { hrefTo } from "./lib/nav";
import { words } from "@seikika/ui/entity";
import RunOutputs from "./RunOutputs.vue";
import { activeStates, externalLinks, otherOutputs, timeTaken, type Execution, type RunEvent } from "./lib/run-progress";
import ActionValues from "./ActionValues.vue";

interface Verification {
  held?: boolean; held_before?: boolean | null; postcondition?: string; snapshot?: string;
  child?: Verification | null;
  [key: string]: unknown;
}
interface Run extends Execution {
  id: string; action: string; entity: string; state: string; started?: string;
  can_review?: boolean; can_cancel?: boolean;
  requested_by?: string; pending_approvers?: string[]; error?: string;
  events?: RunEvent[]; inputs?: Record<string, unknown>; effects?: unknown[];
  verification?: Verification;
  executor?: string; via?: string; portal?: string; snapshot?: string; action_version?: string;
}
const props = defineProps<{ request: ActionRequest; runId?: string; entity?: string; executionEntity?: string; viewer?: string }>();
const run = ref<Run>();
const runs = ref<Run[]>([]);
const problem = ref("");
const loading = ref(false);
const background = ref(false);
const search = ref("");
const stateFilter = ref("all");
const visibleCount = ref(25);
const liveUpdateError = ref("");
const linkStatus = ref("");
const shareUrl = ref("");
const shareField = ref<HTMLInputElement>();
const needsAttention = new Set(["failed", "unverified", "timed_out"]);
const filteredRuns = computed(() => {
  const query = search.value.trim().toLowerCase();
  return runs.value.filter(item => {
    const matchingState = stateFilter.value === "all"
      || (stateFilter.value === "mine" && item.requested_by === props.viewer)
      || (stateFilter.value === "open" && activeStates.has(item.state))
      || (stateFilter.value === "attention" && needsAttention.has(item.state))
      || item.state === stateFilter.value;
    return matchingState && (!query || [item.action, item.entity, item.id, item.requested_by]
      .some(field => field?.toLowerCase().includes(query)));
  });
});
watch([search, stateFilter], () => { visibleCount.value = 25; });
const deciding = ref(false);
type Decision = "approve" | "reject" | "cancel";
const decision = ref<Decision>();
const note = ref("");
const reviewProblem = ref("");
const reviewStatus = ref("");
const statusLabel = ref<HTMLElement>();
const reviewNote = ref<HTMLTextAreaElement>();
const reviewStart = ref<HTMLButtonElement>();
const cancelStart = ref<HTMLButtonElement>();
const confirmButton = ref<HTMLButtonElement>();
let revision = 0;
const historyTarget = computed(() => props.executionEntity || props.entity);
const historyHref = computed(() => actionRunHref(undefined, props.entity, props.entity ? run.value?.entity || historyTarget.value : undefined));
const actionsHref = computed(() => hrefTo("actions" + (props.entity ? "?entity=" + encodeURIComponent(props.entity) : "")));
const stateNotes: Record<string, string> = {
  timed_out: "The portal stopped waiting. The work may still finish.",
  awaiting_approval: "The request is waiting for an approval decision.",
  approved: "Approval is complete. Waiting for the executor or the verification result.",
  dispatched: "The executor accepted the dispatch. Check its status and return here for verification.",
  proposed: "The executor proposed a change. Review its merge and verification evidence before closing the run.",
  verifying: "The executor finished. The portal is checking the target condition.",
  unverified: "The portal has no evidence that this run produced the requested effect.",
};
const waitingForFirstDispatch = computed(() => run.value?.state === "awaiting_approval"
  && !run.value.child && !run.value.events?.some(event => event.state === "dispatched" || event.state === "running"));
const links = computed(() => externalLinks(run.value));
const verification = computed(() => {
  let evidence = run.value?.verification;
  while (evidence?.child) evidence = evidence.child;
  return evidence;
});
const verificationResult = computed(() => {
  const evidence = verification.value;
  if (evidence?.held_before === true) return "Condition already held before this run";
  if (evidence?.held === true && evidence.held_before === null) return "Target condition observed, baseline unknown";
  if (evidence?.held === true) return "Target condition observed";
  if (evidence?.held === false) return "Target condition still unmet at the last observation";
  return undefined;
});
/** A finished request ends with what is true now, and how long the reader waited for it. */
const outcome = computed(() => {
  if (!run.value) return;
  if (run.value.state !== "succeeded") return stateNotes[run.value.state];
  const took = timeTaken(run.value);
  const { held, held_before: before } = verification.value ?? {};
  return [held === true && before === false ? "The portal checked the result itself, and what was asked for is there now." : "",
    took ? "It took " + took + " from request to result." : ""].filter(Boolean).join(" ");
});
const actionTitle = computed(() => run.value ? words(run.value.action).replace(/^./, letter => letter.toUpperCase()) : "Action run");
const timestampFormat = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "medium" });
function timeLabel(at: string) {
  const time = new Date(at);
  return Number.isFinite(time.getTime()) ? timestampFormat.format(time) : at;
}
function readable(state: string) {
  if (state === "executor_succeeded") return "Executor finished";
  const label = state.replaceAll("_", " ");
  return label.charAt(0).toUpperCase() + label.slice(1);
}
async function load(quiet = false) {
  const current = ++revision;
  problem.value = "";
  loading.value = true;
  background.value = quiet;
  try {
    const path = props.runId ? "/v1/runs/" + encodeURIComponent(props.runId)
      : "/v1/runs" + (historyTarget.value ? "?entity=" + encodeURIComponent(historyTarget.value) : "");
    const { status, body } = await props.request(path, { method: "GET" });
    if (current !== revision) return;
    const data = body as Run & { runs?: Run[]; detail?: string } | null;
    if (quiet && (status === 0 || status >= 500)) {
      liveUpdateError.value = "Live updates are unavailable. Showing the last loaded status.";
      return;
    }
    if (quiet && [401, 403, 404].includes(status)) run.value = undefined;
    if (status !== 200 || (props.runId ? data?.id !== props.runId || !data?.state : !Array.isArray(data?.runs))) {
      throw new Error(status === 404 ? "This run is unavailable to your account or no longer exists." : data?.detail || "Could not load action runs.");
    }
    liveUpdateError.value = "";
    if (props.runId && data) {
      run.value = data;
      if (decision.value && !availableDecision(decision.value, data)) {
        decision.value = undefined;
        note.value = "";
      }
    } else runs.value = [...data!.runs!].sort((a, b) => (b.started ?? "").localeCompare(a.started ?? "") || a.id.localeCompare(b.id));
  } catch (reason) {
    if (current === revision && (!quiet || !run.value)) {
      run.value = undefined;
      runs.value = [];
      decision.value = undefined;
      note.value = "";
      liveUpdateError.value = "";
      problem.value = reason instanceof Error ? reason.message : "Could not load action runs.";
    } else if (current === revision && quiet) {
      liveUpdateError.value = "Live updates are unavailable. Showing the last loaded status.";
    }
  } finally { if (current === revision) loading.value = false; }
}
async function copyRunLink() {
  const runId = props.runId;
  if (!runId) return;
  const url = new URL(actionRunHref(runId, props.entity, props.executionEntity), location.origin + location.pathname);
  try {
    await navigator.clipboard.writeText(url.href);
    if (runId !== props.runId) return;
    shareUrl.value = "";
    linkStatus.value = "Run link copied.";
  } catch {
    if (runId !== props.runId) return;
    linkStatus.value = "";
    shareUrl.value = url.href;
    await nextTick();
    shareField.value?.select();
  }
}

function availableDecision(choice: Decision, item: Run) {
  return choice === "cancel" ? item.can_cancel === true : item.can_review === true && item.state === "awaiting_approval";
}

async function chooseReview(choice?: Decision) {
  const before = decision.value;
  decision.value = choice;
  reviewProblem.value = "";
  await nextTick();
  if (choice === "cancel") confirmButton.value?.focus();
  else if (choice) reviewNote.value?.focus();
  else if (before === "cancel") cancelStart.value?.focus();
  else reviewStart.value?.focus();
}

const confirmLabel = { approve: "Confirm approval", reject: "Confirm rejection", cancel: "Confirm cancellation" };
const recordedLabel = { approve: "Approval recorded.", reject: "Rejection recorded.", cancel: "Cancellation recorded." };

async function submitReview() {
  const choice = decision.value;
  const selected = run.value;
  if (!choice || !selected || !availableDecision(choice, selected) || deciding.value || loading.value) return;
  const current = revision;
  deciding.value = true;
  reviewProblem.value = "";
  reviewStatus.value = "";
  try {
    const endpoint = choice === "cancel" ? "/cancel" : "/approvals";
    const body = choice === "cancel" ? {} : { decision: choice, ...(note.value.trim() && { note: note.value.trim() }) };
    const result = await props.request("/v1/runs/" + encodeURIComponent(selected.id) + endpoint, {
      method: "POST", body: JSON.stringify(body),
    });
    if (current !== revision) return;
    if (result.status !== 200 && result.status !== 202) {
      const detail = (result.body as { detail?: string } | null)?.detail;
      throw new Error(detail || "Could not record the decision.");
    }
    reviewStatus.value = recordedLabel[choice];
    note.value = "";
  } catch (reason) {
    if (current === revision) {
      const detail = reason instanceof Error ? reason.message : "Could not record the decision.";
      reviewProblem.value = detail + " Check the latest run before trying again.";
    }
  } finally {
    if (current === revision) {
      deciding.value = false;
      decision.value = undefined;
      const runId = props.runId;
      await load();
      await nextTick();
      if (runId === props.runId) statusLabel.value?.focus();
    }
  }
}

watch(() => props.entity, () => { stateFilter.value = "all"; search.value = ""; });
watch([() => props.runId, () => props.entity, () => props.executionEntity, () => props.request], () => {
  liveUpdateError.value = "";
  linkStatus.value = "";
  shareUrl.value = "";
  run.value = undefined;
  runs.value = [];
  decision.value = undefined;
  note.value = "";
  reviewProblem.value = "";
  reviewStatus.value = "";
  deciding.value = false;
  void load();
}, { immediate: true });

let heartbeat: ReturnType<typeof setInterval>;
onMounted(() => {
  heartbeat = setInterval(() => {
    if (run.value && activeStates.has(run.value.state) && !document.hidden && !loading.value && !deciding.value && !decision.value) {
      void load(true);
    }
  }, 3_000);
});
onUnmounted(() => { clearInterval(heartbeat); revision++; });
</script>

<template>
  <section class="report-actions action-run-view" aria-labelledby="action-run-heading">
    <nav aria-label="Action navigation"><a :href="actionsHref">Available actions</a>
      <a v-if="runId" :href="historyHref">Run history</a></nav>
    <header class="action-heading"><h2 id="action-run-heading">{{ runId ? actionTitle : 'Run history' }}</h2>
      <button type="button" :aria-disabled="loading || deciding" @click="!loading && !deciding && load()">Refresh {{ runId ? 'run' : 'history' }}</button>
    </header>
    <p v-if="problem" role="alert">{{ problem }}</p>
    <p v-if="liveUpdateError" class="sub" role="status">{{ liveUpdateError }}</p>
    <p v-if="loading && !background" role="status">Loading {{ runId ? 'run' : 'history' }}…</p>
    <template v-if="runId && run">
      <div class="action-outcome">
        <p ref="statusLabel" :data-state="run.state" class="action-state action-state-pill" tabindex="-1" role="status">{{ readable(run.state) }}</p>
        <p v-if="outcome">{{ outcome }}</p>
      </div>
      <p v-if="run.error" role="status">{{ run.error }}</p>
      <RunOutputs :run="run" />
      <ul v-if="links.length" class="report-filters action-external-links" aria-label="External run evidence">
        <li v-for="link in links" :key="link.href"><a :href="link.href" rel="noreferrer">{{ link.label }}</a></li>
      </ul>
      <dl class="action-facts">
        <dt>Target</dt><dd><a :href="hrefTo('entity/' + encodeURIComponent(run.entity))">{{ run.entity }}</a></dd>
        <template v-if="run.requested_by"><dt>Requested by</dt><dd>{{ run.requested_by }}</dd></template>
        <template v-if="run.state === 'awaiting_approval' && run.pending_approvers?.length"><dt>Awaiting approval from</dt><dd>{{ run.pending_approvers.join(', ') }}</dd></template>
      </dl>
      <div class="report-filters action-share">
        <button type="button" @click="copyRunLink">Copy run link</button>
        <span v-if="linkStatus" role="status">{{ linkStatus }}</span>
      </div>
      <label v-if="shareUrl" class="report-field">Run link <input ref="shareField" :value="shareUrl" readonly /></label>
      <section v-if="run.verification">
        <h3>Verification evidence</h3>
        <p v-if="verificationResult"><strong>{{ verificationResult }}</strong></p>
        <dl v-if="verification?.postcondition || verification?.snapshot" class="action-facts">
          <template v-if="verification.postcondition"><dt>Condition</dt><dd><code>{{ verification.postcondition }}</code></dd></template>
          <template v-if="verification.snapshot"><dt>Observed snapshot</dt><dd><code>{{ verification.snapshot }}</code></dd></template>
        </dl>
        <details><summary>Verification record</summary><ActionValues :value="run.verification" /></details>
      </section>
      <section v-if="run.effects?.length"><h3>Requested changes</h3><ActionValues :value="run.effects" /></section>
      <details v-if="run.inputs && Object.keys(run.inputs).length" :open="run.state === 'awaiting_approval' && availableDecision('approve', run)"><summary>Submitted inputs</summary><ActionValues :value="run.inputs" /></details>
      <p v-if="reviewProblem" role="alert">{{ reviewProblem }}</p>
      <p v-if="reviewStatus" role="status">{{ reviewStatus }}</p>
      <section v-if="availableDecision('approve', run) || availableDecision('cancel', run)" aria-labelledby="review-action-heading">
        <h3 id="review-action-heading">{{ availableDecision('approve', run) ? 'Review request' : 'Manage run' }}</h3>
        <p v-if="availableDecision('approve', run)">Confirm the target, requested changes and submitted inputs above. The action can start after the last approval.</p>
        <div v-if="!decision" class="report-filters">
          <template v-if="availableDecision('approve', run)">
            <button ref="reviewStart" type="button" :disabled="loading" @click="chooseReview('approve')">Approve</button>
            <button type="button" :disabled="loading" @click="chooseReview('reject')">Reject</button>
          </template>
          <button v-if="availableDecision('cancel', run)" ref="cancelStart" type="button" :disabled="loading" @click="chooseReview('cancel')">Cancel run</button>
        </div>
        <form v-else @submit.prevent="submitReview">
          <template v-if="decision === 'cancel'">
            <p v-if="waitingForFirstDispatch">Cancelling withdraws this request from approval.</p>
            <p v-else>Check the target and any external workflow or proposal. It can continue after the portal records cancellation.</p>
          </template>
          <label v-else class="report-field">Decision note (optional)<textarea ref="reviewNote" v-model="note" rows="2" :disabled="deciding"></textarea></label>
          <div class="report-filters">
            <button ref="confirmButton" type="submit" :disabled="deciding || loading">{{ deciding ? 'Recording…' : confirmLabel[decision] }}</button>
            <button type="button" :disabled="deciding" @click="chooseReview()">Back</button>
          </div>
        </form>
      </section>
      <details v-if="Object.keys(otherOutputs(run.outputs)).length" :open="run.state === 'succeeded'"><summary>{{ run.state === 'succeeded' ? 'What it made' : 'Executor output' }}</summary><ActionValues :value="otherOutputs(run.outputs)" /></details>
      <details>
        <summary>Run metadata</summary>
        <dl class="action-facts">
          <dt>Run ID</dt><dd><code>{{ run.id }}</code></dd>
          <template v-if="run.portal"><dt>Portal</dt><dd>{{ run.portal }}</dd></template>
          <template v-if="run.action_version"><dt>Action version</dt><dd><code>{{ run.action_version }}</code></dd></template>
          <template v-if="run.via"><dt>Submitted via</dt><dd>{{ run.via }}</dd></template>
          <template v-if="run.executor"><dt>Executor</dt><dd>{{ run.executor }}</dd></template>
          <template v-if="run.snapshot"><dt>Preview snapshot</dt><dd><code>{{ run.snapshot }}</code></dd></template>
          <template v-if="typeof run.child?.id === 'string'"><dt>Child run ID</dt><dd><code>{{ run.child.id }}</code></dd></template>
        </dl>
      </details>
      <section v-if="run.events?.length"><h3>Run timeline</h3>
        <ol class="action-timeline"><li v-for="(event, i) in run.events" :key="i">
          <strong>{{ readable(event.state) }}</strong><span v-if="event.by"> · {{ event.by }}</span>
          <time :datetime="event.at" :title="event.at">{{ timeLabel(event.at) }}</time><p v-if="event.note">{{ event.note }}</p>
        </li></ol>
      </section>
    </template>
    <template v-else-if="!runId && !problem && !loading">
      <p v-if="historyTarget">Run target · {{ historyTarget }}</p>
      <p v-if="!runs.length">Nobody has run {{ historyTarget ? 'an action on this' : 'an action' }} that you can see.</p>
      <template v-else>
        <div class="action-history-filters">
          <label class="report-field">Find runs <input v-model="search" type="search" placeholder="Action, target or run ID" /></label>
          <label class="report-field">Status or requester
            <select v-model="stateFilter">
              <option value="all">All runs</option>
              <option v-if="viewer" value="mine">My requests</option>
              <option value="awaiting_approval">Awaiting approval</option>
              <option value="open">In progress</option>
              <option value="attention">Needs attention</option>
            </select>
          </label>
        </div>
        <p v-if="!filteredRuns.length" role="status">No runs match these filters.</p>
        <ul v-else class="action-run-list">
          <li v-for="item in filteredRuns.slice(0, visibleCount)" :key="item.id">
            <a :href="actionRunHref(item.id, entity, executionEntity)"><strong>{{ item.action }}</strong> · {{ item.entity }}</a>
            <span :data-state="item.state" class="action-state-pill">{{ readable(item.state) }}</span>
            <small v-if="item.started || item.requested_by">
              <time v-if="item.started" :datetime="item.started" :title="item.started">{{ timeLabel(item.started) }}</time>
              <template v-if="item.requested_by">{{ item.started ? ' · ' : '' }}{{ item.requested_by }}</template>
            </small>
          </li>
        </ul>
        <button v-if="visibleCount < filteredRuns.length" type="button" @click="visibleCount += 25">Show more runs</button>
      </template>
    </template>
  </section>
</template>
