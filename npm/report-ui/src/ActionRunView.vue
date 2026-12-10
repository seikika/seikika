<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { actionRunHref, type ActionRequest } from "./action-request";
import { hrefTo } from "./lib/nav";
import ActionValues from "./ActionValues.vue";

interface Entry { at: string; state: string; by?: string; note?: string }
interface Run {
  id: string; action: string; entity: string; state: string; started?: string;
  can_review?: boolean;
  requested_by?: string; pending_approvers?: string[]; error?: string;
  events?: Entry[]; inputs?: Record<string, unknown>; effects?: unknown[];
  verification?: Record<string, unknown>; outputs?: Record<string, unknown>;
}
const props = defineProps<{ request: ActionRequest; runId?: string; entity?: string }>();
const run = ref<Run>();
const runs = ref<Run[]>([]);
const problem = ref("");
const loading = ref(false);
const background = ref(false);
const deciding = ref(false);
const decision = ref<"approve" | "reject">();
const note = ref("");
const reviewProblem = ref("");
const reviewStatus = ref("");
const statusLabel = ref<HTMLElement>();
const reviewNote = ref<HTMLTextAreaElement>();
const reviewStart = ref<HTMLButtonElement>();
let revision = 0;
const historyHref = computed(() => actionRunHref(undefined, props.entity));
const actionsHref = computed(() => hrefTo("actions" + (props.entity ? "?entity=" + encodeURIComponent(props.entity) : "")));
function readable(state: string) {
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
      : "/v1/runs" + (props.entity ? "?entity=" + encodeURIComponent(props.entity) : "");
    const { status, body } = await props.request(path, { method: "GET" });
    if (current !== revision) return;
    const data = body as Run & { runs?: Run[]; detail?: string } | null;
    if (quiet && (status === 0 || status >= 500)) return;
    if (quiet && [401, 403, 404].includes(status)) run.value = undefined;
    if (status !== 200 || (props.runId ? data?.id !== props.runId || !data?.state : !Array.isArray(data?.runs))) {
      throw new Error(status === 404 ? "This run is unavailable to your account or no longer exists." : data?.detail || "Could not load action runs.");
    }
    if (props.runId && data) {
      run.value = data;
      if (data.can_review !== true || data.state !== "awaiting_approval") {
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
      problem.value = reason instanceof Error ? reason.message : "Could not load action runs.";
    }
  } finally { if (current === revision) loading.value = false; }
}
async function chooseReview(choice?: "approve" | "reject") {
  decision.value = choice;
  reviewProblem.value = "";
  await nextTick();
  if (choice) reviewNote.value?.focus();
  else reviewStart.value?.focus();
}

async function submitReview() {
  const choice = decision.value;
  const selected = run.value;
  if (!choice || !selected?.can_review || deciding.value || loading.value) return;
  const current = revision;
  deciding.value = true;
  reviewProblem.value = "";
  reviewStatus.value = "";
  try {
    const result = await props.request("/v1/runs/" + encodeURIComponent(selected.id) + "/approvals", {
      method: "POST", body: JSON.stringify({ decision: choice, ...(note.value.trim() && { note: note.value.trim() }) }),
    });
    if (current !== revision) return;
    if (result.status !== 200 && result.status !== 202) {
      const detail = (result.body as { detail?: string } | null)?.detail;
      throw new Error(detail || "Could not record the decision.");
    }
    reviewStatus.value = choice === "approve" ? "Approval recorded." : "Rejection recorded.";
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

watch([() => props.runId, () => props.entity, () => props.request], () => {
  run.value = undefined;
  runs.value = [];
  decision.value = undefined;
  note.value = "";
  reviewProblem.value = "";
  reviewStatus.value = "";
  deciding.value = false;
  void load();
}, { immediate: true });

const activeStates = new Set(["confirmed", "awaiting_approval", "approved", "dispatched", "running", "proposed", "verifying"]);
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
    <header class="action-heading"><h2 id="action-run-heading">{{ runId ? run?.action || 'Action run' : 'Run history' }}</h2>
      <button type="button" :disabled="loading || deciding" @click="load()">Refresh {{ runId ? 'run' : 'history' }}</button>
    </header>
    <p v-if="problem" role="alert">{{ problem }}</p>
    <p v-if="loading && !background" role="status">Loading {{ runId ? 'run' : 'history' }}…</p>
    <template v-if="runId && run">
      <p ref="statusLabel" class="action-state" tabindex="-1" role="status">{{ readable(run.state) }}</p>
      <p v-if="run.error" role="status">{{ run.error }}</p>
      <dl class="action-facts">
        <dt>Target</dt><dd>{{ run.entity }}</dd>
        <template v-if="run.requested_by"><dt>Requested by</dt><dd>{{ run.requested_by }}</dd></template>
        <template v-if="run.state === 'awaiting_approval' && run.pending_approvers?.length"><dt>Awaiting approval from</dt><dd>{{ run.pending_approvers.join(', ') }}</dd></template>
        <dt>Run ID</dt><dd><code>{{ run.id }}</code></dd>
      </dl>
      <section v-if="run.effects?.length"><h3>Requested changes</h3><ActionValues :value="run.effects" /></section>
      <section v-if="run.verification"><h3>Verification evidence</h3><ActionValues :value="run.verification" /></section>
      <details v-if="run.inputs && Object.keys(run.inputs).length"><summary>Submitted inputs</summary><ActionValues :value="run.inputs" /></details>
      <p v-if="reviewProblem" role="alert">{{ reviewProblem }}</p>
      <p v-if="reviewStatus" role="status">{{ reviewStatus }}</p>
      <section v-if="run.can_review && run.state === 'awaiting_approval'" aria-labelledby="review-action-heading">
        <h3 id="review-action-heading">Review request</h3>
        <p>Confirm the target, requested changes and submitted inputs above. The action can start after the last approval.</p>
        <div v-if="!decision" class="report-filters">
          <button ref="reviewStart" type="button" :disabled="loading" @click="chooseReview('approve')">Approve</button>
          <button type="button" :disabled="loading" @click="chooseReview('reject')">Reject</button>
        </div>
        <form v-else @submit.prevent="submitReview">
          <label class="report-field">Decision note (optional)<textarea ref="reviewNote" v-model="note" rows="2" :disabled="deciding"></textarea></label>
          <div class="report-filters">
            <button type="submit" :disabled="deciding || loading">{{ deciding ? 'Recording…' : decision === 'approve' ? 'Confirm approval' : 'Confirm rejection' }}</button>
            <button type="button" :disabled="deciding" @click="chooseReview()">Back</button>
          </div>
        </form>
      </section>
      <details v-if="run.outputs && Object.keys(run.outputs).length"><summary>Executor output</summary><ActionValues :value="run.outputs" /></details>
      <section v-if="run.events?.length"><h3>Run timeline</h3>
        <ol class="action-timeline"><li v-for="(event, i) in run.events" :key="i">
          <strong>{{ readable(event.state) }}</strong><span v-if="event.by"> · {{ event.by }}</span>
          <time :datetime="event.at">{{ event.at }}</time><p v-if="event.note">{{ event.note }}</p>
        </li></ol>
      </section>
    </template>
    <template v-else-if="!runId && !problem && !loading">
      <p v-if="entity">Target · {{ entity }}</p>
      <p v-if="!runs.length">No visible runs{{ entity ? ' for this target' : '' }}.</p>
      <ul v-else class="action-run-list"><li v-for="item in runs" :key="item.id">
        <a :href="actionRunHref(item.id, entity)"><strong>{{ item.action }}</strong> · {{ item.entity }}</a>
        <span>{{ readable(item.state) }}</span><small v-if="item.started"><time :datetime="item.started">{{ item.started }}</time></small>
      </li></ul>
    </template>
  </section>
</template>
