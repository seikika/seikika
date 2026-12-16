<script setup lang="ts">
/**
 * Identify an available operation and its prerequisites before requesting a change.
 * @pageId actions
 * @audience operator
 * @task choose-action
 * @alternative actions.runs - Run history describes existing requests.
 */
/**
 * Inspect a selected operation and its target before acting.
 * @pageId action
 * @audience operator
 * @task inspect-action
 * @alternative actions - The actions list helps choose among operations.
 */
import { computed, nextTick, ref, watch } from "vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { hrefTo } from "./lib/nav";
import { kindTitle } from "./lib/kind-title";
import { actionRunHref, type ActionRequest } from "./action-request";
import ActionDefinitions from "./views/ActionDefinitions.vue";
import ActionValues from "./ActionValues.vue";
import { entityLabel } from "./lib/explore";
import type { ActionInput, ReportAction, ReportData } from "./types";
import { sourceLabel } from "./lib/federation";

const props = defineProps<{ data: ReportData; id?: string; entity?: string; request?: ActionRequest }>();
const emit = defineEmits<{ select: [id: string] }>();
const chosen = ref<number>(0);
const actionSearch = ref("");
const target = ref("");
const inputs = ref<Record<string, string | boolean>>(Object.create(null));
interface ActionPreview {
  effects?: unknown; warnings?: string[]; blockers?: string[];
  approval?: unknown; confirm_token?: string; executor_preview?: boolean;
  executor?: string; entity?: string; postcondition?: { check: string; within: string } | null;
  child?: ActionPreview;
}
const preview = ref<ActionPreview & { entered?: Record<string, unknown> }>();
const executionPreview = computed(() => {
  let current = preview.value;
  // A forwarding portal wraps its child's own preview.
  while (current?.child) current = current.child;
  return current;
});
const previewInvalidated = ref(false);
const previewHeading = ref<HTMLElement>();
const receiptHeading = ref<HTMLElement>();
const requestProblem = ref<HTMLElement>();
const approval = computed(() => {
  const value = preview.value?.approval;
  if (!value || typeof value !== "object" || !("required" in value) || typeof value.required !== "boolean") return null;
  return value as { required: boolean; approvers?: unknown[]; by_review?: boolean };
});
const result = ref("");
interface RunStatus { id: string; state: string; error?: string; pending_approvers?: string[] }
const run = ref<RunStatus>();
const error = ref("");
const uncertainSubmission = ref(false);
const busy = ref(false);
const pending = ref<"preview" | "dispatch" | "status" | null>(null);
let revision = 0;
const actions = computed(() => (props.data.actions ?? []).filter(action => !props.entity || action.entities.includes(props.entity)));
const action = computed(() => actions.value[chosen.value]);
const matchedActions = computed(() => {
  const query = actionSearch.value.trim().toLowerCase();
  return actions.value.map((item, index) => ({ item, index })).filter(({ item }) =>
    !query || [title(item), item.description, kindTitle(props.data, item.kind)]
      .some(text => text?.toLowerCase().includes(query)));
});
const chosenInResults = computed(() => matchedActions.value.some(({ index }) => index === chosen.value));
const live = computed(() => Boolean(props.request && action.value && !action.value.previewOnly));
const historyTarget = computed(() => props.entity && live.value ? action.value?.target ?? props.entity : props.entity);
const properties = computed(() => Object.entries(action.value?.inputs?.properties ?? {}));

watch(() => props.entity, () => { actionSearch.value = ""; });
watch([actions, () => props.id], () => {
  chosen.value = props.id ? actions.value.findIndex(action => action.catalogId === props.id) : 0;
}, { immediate: true });
watch([action, () => props.entity], () => {
  target.value = props.entity ?? action.value?.entities[0] ?? "";
  inputs.value = Object.assign(Object.create(null), Object.fromEntries(properties.value.map(([name, item]) => {
    const value = item.default;
    const optionalBoolean = item.type === "boolean" && value == null && !action.value?.inputs?.required?.includes(name);
    return [name, optionalBoolean ? "" : item.type === "boolean" && !item.enum?.length ? value === true : value == null
      ? "" : typeof value === "object" ? JSON.stringify(value) : String(value)];
  })));
}, { immediate: true });
watch([action, target, inputs], () => {
  revision++;
  if (preview.value) previewInvalidated.value = true;
  preview.value = undefined;
  result.value = "";
  error.value = "";
  busy.value = false;
  pending.value = null;
}, { deep: true });
watch([action, target], () => {
  run.value = undefined;
  uncertainSubmission.value = false;
});
const submitLabel = computed(() => {
  if (approval.value?.by_review) return "Open review proposal";
  if (approval.value?.required) return "Submit for approval";
  return "Run action";
});

function title(item: ReportAction) {
  const source = sourceLabel(props.data, item.source) || item.portal?.name;
  return item.name + (source ? " · " + source : "");
}

function selectAction(event: Event) {
  const { value } = event.target as HTMLSelectElement;
  const id = actions.value[Number(value)]?.catalogId;
  if (id) emit("select", id);
}

function label(id: string) {
  const name = entityLabel(props.data, id);
  const original = props.data.entitySources?.[id]?.original ?? id;
  return name === original ? original : name + " · " + original;
}

function options(name: string, input: ActionInput) {
  return action.value?.choices?.[name]?.[target.value] ?? input.enum;
}

function value(input: ActionInput, raw: string | boolean) {
  if (input.type === "boolean") return raw === true || raw === "true";
  if (input.type === "integer" || input.type === "number") {
    const n = Number(raw);
    if (!Number.isFinite(n) || input.type === "integer" && !Number.isInteger(n)) throw new Error("Enter a valid number.");
    return n;
  }
  if (input.type === "array" || input.type === "object") {
    let parsed: unknown;
    try { parsed = JSON.parse(String(raw)); } catch { throw new Error("Enter valid JSON for " + (input.title ?? "this field") + "."); }
    if (input.type === "array" ? !Array.isArray(parsed) : !parsed || Array.isArray(parsed) || typeof parsed !== "object") {
      throw new Error("Enter a JSON " + input.type + ".");
    }
    return parsed;
  }
  return raw;
}

function inputsFor(item: ReportAction) {
  const values: Record<string, unknown> = Object.create(null);
  for (const [name, input] of properties.value) {
    const raw = inputs.value[name];
    if (raw === "" || raw === undefined) {
      if (item.inputs?.required?.includes(name)) throw new Error((input.title ?? name) + " is required.");
    } else {
      const parsed = value(input, raw);
      const allowed = options(name, input);
      if (allowed && !allowed.some(option => option === parsed)) {
        throw new Error("Choose an allowed value for " + (input.title ?? name) + ".");
      }
      values[name] = parsed;
    }
  }
  return values;
}

function show(v: unknown) {
  return typeof v === "string" ? v : JSON.stringify(v, null, 2);
}

function reviewPreview() {
  previewHeading.value?.focus({ preventScroll:true });
  previewHeading.value?.scrollIntoView({ block:"start" });
}

async function submit(dispatch: boolean) {
  const item = action.value;
  if (!item || busy.value || (dispatch && (!live.value || !preview.value?.confirm_token || preview.value.blockers?.length))) return;
  const id = ++revision;
  error.value = "";
  result.value = "";
  busy.value = true;
  pending.value = dispatch ? "dispatch" : "preview";
  if (!dispatch) {
    preview.value = undefined;
    previewInvalidated.value = false;
  }
  let requestSent = false;
  let responseStatus: number | undefined;
  try {
    const parameters = inputsFor(item);
    if (!live.value || !props.request) {
      preview.value = { effects: { action: item.name, target: target.value && label(target.value), inputs: parameters, executor: item.executor },
        approval: item.approval, executor_preview: false };
      await nextTick();
      if (id === revision) reviewPreview();
      return;
    }
    const uri = "/v1/actions/" + encodeURIComponent(item.name) + (dispatch ? "/runs" : "/previews");
    // A previous run is not the outcome of this new dispatch.
    if (dispatch) run.value = undefined;
    requestSent = true;
    const response = await props.request(uri, { method: "POST", body: JSON.stringify({
      entity: item.target || target.value || null, inputs: parameters,
      ...(dispatch ? { confirm_token: preview.value?.confirm_token } : {}),
    }) });
    if (id !== revision) return;
    responseStatus = response.status;
    const body = response.body as { detail?: string; id?: string; state?: string; error?: string; pending_approvers?: string[] } & NonNullable<typeof preview.value>;
    if (response.status < 200 || response.status >= 300) throw new Error(body?.detail || "Action request failed. Please try again.");
    if (dispatch) {
      if (!body?.id) {
        responseStatus = undefined;
        throw new Error("The portal did not return a run ID.");
      }
      uncertainSubmission.value = false;
      run.value = { id: body.id, state: body.state ?? "unknown", error: body.error, pending_approvers: body.pending_approvers };
      result.value = "Action submitted.";
      preview.value = undefined;
      await nextTick();
      if (id === revision) receiptHeading.value?.focus();
    } else {
      if (!body || typeof body !== "object" || Array.isArray(body)) throw new Error("The portal did not return a preview.");
      preview.value = { ...body, entered:parameters };
      await nextTick();
      if (id === revision) reviewPreview();
    }
  } catch (reason) {
    if (id === revision) {
      if (dispatch) preview.value = undefined;
      const detail = reason instanceof Error ? reason.message : String(reason);
      const uncertain = dispatch && requestSent && (responseStatus == null || responseStatus === 0 || responseStatus >= 500);
      if (uncertain) uncertainSubmission.value = true;
      error.value = uncertain ? detail + " The action may have been submitted. Contact your portal operator to check before trying again." : detail;
      await nextTick();
      if (id === revision) requestProblem.value?.focus();
    }
  } finally {
    if (id === revision) { busy.value = false; pending.value = null; }
  }
}

async function checkRun() {
  if (!run.value || !props.request || busy.value) return;
  const id = revision;
  const runId = run.value.id;
  busy.value = true;
  pending.value = "status";
  error.value = "";
  try {
    const response = await props.request("/v1/runs/" + encodeURIComponent(runId), { method: "GET" });
    if (id !== revision) return;
    const body = response.body as { state?: string; detail?: string; error?: string; pending_approvers?: string[] } | null;
    if (response.status !== 200 || !body?.state) throw new Error(body?.detail ?? "Could not check the run status.");
    run.value = { id: runId, state: body.state, error: body.error, pending_approvers: body.pending_approvers };
  } catch (reason) {
    if (id === revision) error.value = reason instanceof Error ? reason.message : String(reason);
  } finally {
    if (id === revision) { busy.value = false; pending.value = null; }
  }
}
</script>

<template>
  <section class="report-actions">
    <header class="action-heading"><h2>Actions</h2>
      <a v-if="request" :href="actionRunHref(undefined, entity, historyTarget)">Run history</a>
    </header>
    <div v-if="entity" class="action-target-bar">
      <p>Target <a :href="hrefTo('entity/' + encodeURIComponent(entity))">{{ label(entity) }}</a></p>
      <a :href="hrefTo('actions')">All actions</a>
    </div>
    <ActionDefinitions v-if="!actions.length && !entity && !id" :data="data" :connected="Boolean(request)" />
    <p v-else-if="!actions.length" class="sub">{{ entity ? "No actions are available for this target in the current snapshot." : "No actions are available in the current snapshot." }}</p>
    <template v-else>
      <label v-if="actions.length > 1" class="report-field">Find actions
        <input v-model="actionSearch" type="search" placeholder="Name, description, target kind or portal" :disabled="busy" />
      </label>
      <p v-if="actionSearch.trim() && !matchedActions.length" class="sub" role="status">No actions match your search.</p>
      <label class="report-field">Action
        <select v-model.number="chosen" :disabled="busy" @change="selectAction">
          <option v-if="!action" :value="-1" disabled>Choose an action</option>
          <option v-else-if="!chosenInResults" :value="chosen">{{ title(action) }} (selected)</option>
          <option v-for="{ item, index } in matchedActions" :key="index" :value="index">{{ title(item) }}</option>
        </select>
      </label>
      <p v-if="!action" class="empty">This action is unavailable in this snapshot.</p>
      <SectionCard v-else :title="action.name" heading="h3">
        <p v-if="action.description" class="action-description">{{ action.description }}</p>
        <p v-if="live" class="sub">Preview the target and approval policy first. Only confirmation sends the request. Follow the run to see its outcome.</p>
        <details class="action-config">
          <summary>Action configuration</summary>
          <dl class="action-facts">
            <dt>Owning portal</dt><dd>{{ sourceLabel(data, action.source) || action.portal?.name || "Local portal" }}</dd>
            <dt>Target kind</dt><dd>{{ kindTitle(data, action.kind) }}</dd>
            <dt>Executor</dt><dd><code>{{ action.executor }}</code></dd>
            <template v-if="action.permission"><dt>Required permission</dt><dd><code>{{ action.permission }}</code></dd></template>
            <template v-if="action.approval"><dt>Approval policy</dt><dd><code>{{ action.approval }}</code></dd></template>
          </dl>
          <p><a href="https://seikika.com/operators/actions/">Define and test an action</a></p>
        </details>
        <form @submit.prevent="submit(false)">
          <fieldset :disabled="busy" class="report-action-fields">
          <label v-if="!entity && action.entities.length" class="report-field">Target
            <select v-model="target">
              <option v-for="id in action.entities" :key="id" :value="id">{{ label(id) }}</option>
            </select>
          </label>
          <label v-for="[name, input] in properties" :key="name" class="report-field">
            {{ input.title ?? name }}<template v-if="action.inputs?.required?.includes(name)"> (required)</template>
            <select v-if="options(name, input)" v-model="inputs[name]" :aria-required="action.inputs?.required?.includes(name) || undefined">
              <option value="">Select a value</option>
              <option v-for="option in options(name, input)" :key="String(option)" :value="String(option)">{{ option }}</option>
            </select>
            <select v-else-if="input.type === 'boolean' && input.default == null && !action.inputs?.required?.includes(name)" v-model="inputs[name]">
              <option value="">Not specified</option><option value="true">Yes</option><option value="false">No</option>
            </select>
            <input v-else-if="input.type === 'boolean'" v-model="inputs[name]" type="checkbox" />
            <textarea v-else-if="input.type === 'array' || input.type === 'object'" v-model="inputs[name] as string" :aria-required="action.inputs?.required?.includes(name) || undefined"
              :placeholder="input.type === 'array' ? '[]' : '{}'" rows="3"></textarea>
            <input v-else v-model="inputs[name]" :aria-required="action.inputs?.required?.includes(name) || undefined" :type="input.type === 'integer' || input.type === 'number' ? 'number' : 'text'"
              :step="input.type === 'integer' ? '1' : 'any'" />
            <small v-if="input.description" class="sub">{{ input.description }}</small>
          </label>
          <div class="report-filters">
            <button type="submit" :disabled="busy">Preview action</button>
          </div>
          </fieldset>
          <p v-if="!request" class="sub">Preview only in this report. Open the running portal to submit a request.</p>
          <p v-else-if="!live" class="sub">Preview only in this portal. Submit the request in the action's owning portal.</p>
          <p v-if="previewInvalidated" class="sub" role="status">Selection updated. Preview again to review the new request.</p>
          <p v-if="pending" role="status">{{ pending === "preview" ? "Preparing preview…" : pending === "dispatch" ? "Submitting action…" : "Checking run status…" }}</p>
        </form>
        <p v-if="error" ref="requestProblem" role="alert" tabindex="-1">{{ error }}</p>
        <p v-if="uncertainSubmission">
          <a :href="actionRunHref(undefined, entity || target, action.target || target)">Check recent runs for this target</a>
        </p>
        <div v-if="result || run" role="status">
          <h4 v-if="result" ref="receiptHeading" tabindex="-1">{{ result }}</h4>
          <p v-if="run">Run <code>{{ run.id }}</code> · Status: {{ run.state }}</p>
          <p v-if="run?.pending_approvers?.length">Awaiting approval from {{ run.pending_approvers.join(", ") }}.</p>
          <p v-if="run"><a :href="actionRunHref(run.id, entity, historyTarget)">Open run details</a></p>
          <p v-if="run?.error">Run detail: {{ run.error }}</p>
        </div>
        <button v-if="run" type="button" :disabled="busy" @click="checkRun">{{ pending === "status" ? "Checking status…" : "Check run status" }}</button>
        <div v-if="preview" class="action-preview" role="region" aria-labelledby="action-preview-heading">
          <h3 id="action-preview-heading" ref="previewHeading" tabindex="-1">Review request</h3>
          <p v-if="live && !busy && !run && !uncertainSubmission">Preview only. No request has been submitted yet.</p>
          <dl v-if="preview.entity || target" class="action-facts">
            <dt>Target</dt><dd>{{ label(target || preview.entity || "") }}</dd>
            <template v-if="target && preview.entity && preview.entity !== target">
              <dt>Portal execution target</dt><dd>{{ preview.entity }}</dd>
            </template>
          </dl>
          <details v-if="live && preview.entered && Object.keys(preview.entered).length" :open="Object.keys(preview.entered).length <= 3">
            <summary>Values for this request</summary>
            <ActionValues :value="preview.entered" />
          </details>
          <p v-if="!live" class="sub">This preview shows the submitted inputs and executor.</p>
          <p v-else-if="executionPreview?.executor_preview === false" class="sub">The executor did not provide a preview of its effects.</p>
          <template v-if="preview.blockers?.length">
            <h4>Blockers</h4>
            <ul><li v-for="(line, index) in preview.blockers" :key="index">{{ line }}</li></ul>
          </template>
          <template v-if="preview.warnings?.length">
            <h4>Warnings</h4>
            <ul><li v-for="(line, index) in preview.warnings" :key="index">{{ line }}</li></ul>
          </template>
          <template v-if="preview.effects != null && (!Array.isArray(preview.effects) || preview.effects.length)">
            <h4>{{ live ? 'Requested changes' : 'Submitted values' }}</h4>
            <ActionValues :value="preview.effects" />
          </template>
          <p v-else-if="live && executionPreview?.executor_preview">The executor reported no changes for these inputs.</p>
          <template v-if="approval">
            <p>{{ approval.by_review ? "Approval happens on the change proposal" : approval.required ? "Approval required" : "No approval required" }}</p>
            <p v-if="approval.required && approval.approvers?.length">Approvers: {{ approval.approvers.map(show).join(", ") }}</p>
          </template>
          <p v-else-if="preview.approval">Approval <code>{{ show(preview.approval) }}</code></p>
          <template v-if="executionPreview?.postcondition">
            <h4>What the portal will verify</h4>
            <p><code>{{ executionPreview.postcondition.check }}</code> · within {{ executionPreview.postcondition.within }}</p>
          </template>
          <p v-else-if="live && executionPreview?.postcondition === null && !['change', 'seikika'].includes(executionPreview.executor ?? action.executor)" class="sub">This action defines no target condition to verify.</p>
          <p v-if="live && preview.blockers?.length" class="sub">Resolve the blockers, then request a fresh preview.</p>
          <p v-else-if="live && !preview.confirm_token" class="sub">Request a fresh preview before submitting.</p>
          <button v-if="live" type="button" class="action-submit" :disabled="busy || !preview.confirm_token || Boolean(preview.blockers?.length)" @click="submit(true)">{{ submitLabel }}</button>
        </div>
      </SectionCard>
      <slot v-if="action?.catalogId" :id="action.catalogId" />
    </template>
  </section>
</template>
