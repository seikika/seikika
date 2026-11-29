<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import type { ActionRequest } from "./action-request";
import type { ActionInput, ReportAction, ReportData } from "./types";
import { publicLink } from "./lib/assessments";
import { sourceLabel } from "./lib/federation";

const props = defineProps<{ data: ReportData; id?: string; entity?: string; request?: ActionRequest }>();
const emit = defineEmits<{ select: [id: string] }>();
const chosen = ref<number>(0);
const target = ref("");
const inputs = ref<Record<string, string | boolean>>(Object.create(null));
const preview = ref<{
  effects?: unknown; warnings?: string[]; blockers?: string[];
  approval?: unknown; confirm_token?: string; executor_preview?: boolean;
}>();
const approval = computed(() => {
  const value = preview.value?.approval;
  if (!value || typeof value !== "object" || !("required" in value) || typeof value.required !== "boolean") return null;
  return value as { required: boolean; approvers?: unknown[] };
});
const result = ref("");
interface RunStatus {
  id: string;
  state: string;
  error?: string;
  pending_approvers?: string[];
  outputs?: { review?: { forge?: string; url?: string; error?: string } };
}
const run = ref<RunStatus>();
const reviewUrl = computed(() => publicLink(run.value?.outputs?.review?.url ?? ""));
const activeStates = ["draft", "confirmed", "dispatching", "running", "verifying"];
const error = ref("");
const busy = ref(false);
const pending = ref<"preview" | "dispatch" | "status" | null>(null);
let revision = 0;
onBeforeUnmount(() => { revision++; });
const actions = computed(() => (props.data.actions ?? []).filter(action => !props.entity || action.entities.includes(props.entity)));
const action = computed(() => actions.value[chosen.value]);
const live = computed(() => Boolean(props.request && action.value && !action.value.previewOnly));
const properties = computed(() => Object.entries(action.value?.inputs?.properties ?? {}));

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
  preview.value = undefined;
  result.value = "";
  error.value = "";
  busy.value = false;
  pending.value = null;
}, { deep: true });
watch([action, target], () => { run.value = undefined; });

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
  return props.data.entitySources?.[id]?.original ?? id;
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

async function readRun(request: ActionRequest, runId: string): Promise<RunStatus> {
  const response = await request("/v1/runs/" + encodeURIComponent(runId), { method: "GET" });
  const body = response.body as (Partial<RunStatus> & { detail?: string }) | null;
  if (response.status !== 200 || !body?.state) throw new Error(body?.detail ?? "Could not check the run status.");
  return { ...body, id: runId, state: body.state };
}

async function followRun(request: ActionRequest, runId: string, id: number) {
  for (let attempt = 0; attempt < 60 && activeStates.includes(run.value?.state ?? ""); attempt++) {
    pending.value = "status";
    await new Promise(resolve => setTimeout(resolve, 500));
    if (id !== revision) return;
    const latest = await readRun(request, runId);
    if (id !== revision) return;
    run.value = latest;
  }
}

async function submit(dispatch: boolean) {
  const item = action.value;
  if (!item || busy.value || (dispatch && (!live.value || !preview.value?.confirm_token || preview.value.blockers?.length))) return;
  const id = ++revision;
  error.value = "";
  result.value = "";
  busy.value = true;
  pending.value = dispatch ? "dispatch" : "preview";
  if (!dispatch) preview.value = undefined;
  let requestSent = false;
  let responseStatus: number | undefined;
  try {
    const parameters = inputsFor(item);
    if (!live.value || !props.request) {
      preview.value = { effects: { action: item.name, target: target.value && label(target.value), inputs: parameters, executor: item.executor },
        approval: item.approval, executor_preview: false };
      return;
    }
    const uri = "/v1/actions/" + encodeURIComponent(item.name) + (dispatch ? "/runs" : "/previews");
    requestSent = true;
    const response = await props.request(uri, { method: "POST", body: JSON.stringify({
      entity: item.target || target.value || null, inputs: parameters,
      ...(dispatch ? { confirm_token: preview.value?.confirm_token } : {}),
    }) });
    if (id !== revision) return;
    responseStatus = response.status;
    const body = response.body as { detail?: string } & Partial<RunStatus> & NonNullable<typeof preview.value>;
    if (response.status < 200 || response.status >= 300) throw new Error(body?.detail || "Action request failed. Please try again.");
    if (dispatch) {
      run.value = body?.id ? { ...body, id: body.id, state: body.state ?? "unknown" } : undefined;
      result.value = "Action submitted.";
      preview.value = undefined;
      if (run.value) await followRun(props.request, run.value.id, id);
    } else {
      preview.value = body;
    }
  } catch (reason) {
    if (id === revision) {
      if (dispatch) preview.value = undefined;
      const detail = reason instanceof Error ? reason.message : String(reason);
      const uncertain = dispatch && requestSent && (responseStatus == null || responseStatus === 0 || responseStatus >= 500);
      error.value = uncertain ? detail + " The action may have been submitted. Check its status before trying again." : detail;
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
    const latest = await readRun(props.request, runId);
    if (id === revision) run.value = latest;
  } catch (reason) {
    if (id === revision) error.value = reason instanceof Error ? reason.message : String(reason);
  } finally {
    if (id === revision) { busy.value = false; pending.value = null; }
  }
}
</script>

<template>
  <section class="report-actions">
    <h2>Actions</h2>
    <p v-if="!actions.length" class="sub">No actions are available for this selection.</p>
    <template v-else>
      <label class="report-field">Action
        <select v-model.number="chosen" :disabled="busy" @change="selectAction">
          <option v-if="!action" :value="-1" disabled>Choose an action</option>
          <option v-for="(item, index) in actions" :key="index" :value="index">{{ title(item) }}</option>
        </select>
      </label>
      <p v-if="!action" class="empty">This action is unavailable in this snapshot.</p>
      <SectionCard v-else :title="action.name" :description="action.description">
        <p class="sub">{{ sourceLabel(data, action.source) || action.portal?.name || "Local portal" }} · {{ action.executor }}</p>
        <form @submit.prevent="submit(false)">
          <fieldset :disabled="busy" class="report-action-fields">
          <label v-if="action.entities.length" class="report-field">Target
            <select v-model="target">
              <option v-for="id in action.entities" :key="id" :value="id">{{ label(id) }}</option>
            </select>
          </label>
          <label v-for="[name, input] in properties" :key="name" class="report-field">
            {{ input.title ?? name }}<template v-if="action.inputs?.required?.includes(name)"> (required)</template>
            <select v-if="options(name, input)" v-model="inputs[name]">
              <option value="">Select a value</option>
              <option v-for="option in options(name, input)" :key="String(option)" :value="String(option)">{{ option }}</option>
            </select>
            <select v-else-if="input.type === 'boolean' && input.default == null && !action.inputs?.required?.includes(name)" v-model="inputs[name]">
              <option value="">Not specified</option><option value="true">Yes</option><option value="false">No</option>
            </select>
            <input v-else-if="input.type === 'boolean'" v-model="inputs[name]" type="checkbox" />
            <textarea v-else-if="input.type === 'array' || input.type === 'object'" v-model="inputs[name] as string"
              :placeholder="input.type === 'array' ? '[]' : '{}'" rows="3"></textarea>
            <input v-else v-model="inputs[name]" :type="input.type === 'integer' || input.type === 'number' ? 'number' : 'text'"
              :step="input.type === 'integer' ? '1' : 'any'" />
            <small v-if="input.description" class="sub">{{ input.description }}</small>
          </label>
          <div class="report-filters">
            <button type="submit" :disabled="busy">Preview action</button>
            <button type="button" :disabled="!live || busy || !preview?.confirm_token || Boolean(preview?.blockers?.length)" @click="submit(true)">Dispatch action</button>
          </div>
          </fieldset>
          <p v-if="!live" class="sub">Preview only. Action dispatch requires a running portal.</p>
          <p v-else-if="preview?.blockers?.length" class="sub">Resolve the blockers below before dispatching.</p>
          <p v-else-if="preview && !preview.confirm_token" class="sub">This preview cannot be dispatched. Request a new preview or contact your portal operator.</p>
          <p v-if="pending" role="status">{{ pending === "preview" ? "Preparing preview…" : pending === "dispatch" ? "Submitting action…" : "Checking run status…" }}</p>
        </form>
        <p v-if="error" role="alert">{{ error }}</p>
        <div v-if="result || run" role="status">
          <p v-if="result">{{ result }}</p>
          <p v-if="run">Run <code>{{ run.id }}</code> · Status: {{ run.state }}</p>
          <p v-if="run?.pending_approvers?.length">Awaiting approval from {{ run.pending_approvers.join(", ") }}.</p>
          <p v-if="run?.error || run?.outputs?.review?.error">Run detail: {{ run.error || run.outputs?.review?.error }}</p>
          <a v-if="reviewUrl" :href="reviewUrl">{{ run?.outputs?.review?.forge === "gitlab" ? "Open merge request" : "Open code review" }}</a>
        </div>
        <button v-if="run" type="button" :disabled="busy" @click="checkRun">{{ pending === "status" ? "Checking status…" : "Check run status" }}</button>
        <div v-if="preview" aria-live="polite">
          <h3>Dispatch preview</h3>
          <p v-if="!live" class="sub">This preview shows the submitted inputs and executor.</p>
          <p v-else-if="preview.executor_preview === false" class="sub">The executor did not provide a preview of its effects.</p>
          <template v-if="preview.blockers?.length">
            <h4>Blockers</h4>
            <ul><li v-for="(line, index) in preview.blockers" :key="index">{{ line }}</li></ul>
          </template>
          <template v-if="preview.warnings?.length">
            <h4>Warnings</h4>
            <ul><li v-for="(line, index) in preview.warnings" :key="index">{{ line }}</li></ul>
          </template>
          <pre v-if="preview.effects != null">{{ show(preview.effects) }}</pre>
          <template v-if="approval">
            <p>{{ approval.required ? "Approval required" : "No approval required" }}</p>
            <p v-if="approval.required && approval.approvers?.length">Approvers: {{ approval.approvers.map(show).join(", ") }}</p>
          </template>
          <p v-else-if="preview.approval">Approval <code>{{ show(preview.approval) }}</code></p>
        </div>
      </SectionCard>
      <slot v-if="action?.catalogId" :id="action.catalogId" />
    </template>
  </section>
</template>
