<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { actionRunHref, type ActionRequest } from "./action-request";
import { hrefTo } from "./lib/nav";
import ActionValues from "./ActionValues.vue";

interface Entry { at: string; state: string; by?: string; note?: string }
interface Run {
  id: string; action: string; entity: string; state: string; started?: string;
  requested_by?: string; pending_approvers?: string[]; error?: string;
  events?: Entry[]; inputs?: Record<string, unknown>; effects?: unknown[];
  verification?: Record<string, unknown>; outputs?: Record<string, unknown>;
}
const props = defineProps<{ request: ActionRequest; runId?: string; entity?: string }>();
const run = ref<Run>();
const runs = ref<Run[]>([]);
const problem = ref("");
const loading = ref(false);
let revision = 0;
const historyHref = computed(() => actionRunHref(undefined, props.entity));
const actionsHref = computed(() => hrefTo("actions" + (props.entity ? "?entity=" + encodeURIComponent(props.entity) : "")));
function readable(state: string) {
  const label = state.replaceAll("_", " ");
  return label.charAt(0).toUpperCase() + label.slice(1);
}
async function load() {
  const current = ++revision;
  problem.value = "";
  loading.value = true;
  try {
    const path = props.runId ? "/v1/runs/" + encodeURIComponent(props.runId)
      : "/v1/runs" + (props.entity ? "?entity=" + encodeURIComponent(props.entity) : "");
    const { status, body } = await props.request(path, { method: "GET" });
    if (current !== revision) return;
    const data = body as Run & { runs?: Run[]; detail?: string } | null;
    if (status !== 200 || (props.runId ? data?.id !== props.runId || !data?.state : !Array.isArray(data?.runs))) {
      throw new Error(status === 404 ? "This run is unavailable to your account or no longer exists." : data?.detail || "Could not load action runs.");
    }
    if (props.runId) run.value = data!;
    else runs.value = [...data!.runs!].sort((a, b) => (b.started ?? "").localeCompare(a.started ?? "") || a.id.localeCompare(b.id));
  } catch (reason) {
    if (current === revision) {
      run.value = undefined;
      runs.value = [];
      problem.value = reason instanceof Error ? reason.message : "Could not load action runs.";
    }
  } finally { if (current === revision) loading.value = false; }
}
watch([() => props.runId, () => props.entity, () => props.request], () => {
  run.value = undefined;
  runs.value = [];
  void load();
}, { immediate: true });
</script>

<template>
  <section class="report-actions action-run-view" aria-labelledby="action-run-heading">
    <nav aria-label="Action navigation"><a :href="actionsHref">Available actions</a>
      <a v-if="runId" :href="historyHref">Run history</a></nav>
    <header class="action-heading"><h2 id="action-run-heading">{{ runId ? run?.action || 'Action run' : 'Run history' }}</h2>
      <button type="button" :disabled="loading" @click="load">Refresh {{ runId ? 'run' : 'history' }}</button>
    </header>
    <p v-if="problem" role="alert">{{ problem }}</p>
    <p v-if="loading" role="status">Loading {{ runId ? 'run' : 'history' }}…</p>
    <template v-if="runId && run">
      <p class="action-state">{{ readable(run.state) }}</p>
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
