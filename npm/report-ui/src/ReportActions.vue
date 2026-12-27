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
import { useWorkspace } from "./lib/workspace";
import { anyOf, principalLabel, words } from "@seikika/ui/entity";
import RunProgress from "./RunProgress.vue";
import type { FollowedRun } from "./lib/run-progress";
import ActionValues from "./ActionValues.vue";
import { entityLabel } from "./lib/explore";
import type { ActionInput, ReportAction, ReportData } from "./types";
import { sourceLabel } from "./lib/federation";

const props = defineProps<{ data: ReportData; id?: string; entity?: string; request?: ActionRequest }>();
const emit = defineEmits<{ select: [id: string] }>();
const workspace = useWorkspace();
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
const run = ref<FollowedRun>();
const sent = ref<Record<string, unknown>>({});
/** In a workspace a sent request takes the form's place, so that nobody sends it twice while they follow it. */
const following = computed(() => workspace() ? run.value : undefined);
const error = ref("");
/** What is wrong with each value the reader entered, by input name. */
const fieldErrors = ref<Record<string, string>>({});
const form = ref<HTMLFormElement>();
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
// JSON keeps no order for the properties, so the required ones follow the order their author listed them in.
const properties = computed(() => {
  const required = action.value?.inputs?.required ?? [];
  const at = (name: string) => required.includes(name) ? required.indexOf(name) : required.length;
  return Object.entries(action.value?.inputs?.properties ?? {}).sort(([a], [b]) => at(a) - at(b));
});
/** What will change, in the executor's own sentences, when it gave one for every change. */
const changes = computed(() => {
  const effects = preview.value?.effects;
  if (!workspace() || !live.value || !Array.isArray(effects)) return [];
  const lines = effects.map(effect => typeof effect === "string" ? effect : (effect as { detail?: unknown } | null)?.detail);
  return lines.every((line): line is string => typeof line === "string" && line !== "") ? lines : [];
});

watch(() => props.entity, () => { actionSearch.value = ""; });
watch([actions, () => props.id], () => {
  chosen.value = props.id ? actions.value.findIndex(action => action.catalogId === props.id) : 0;
}, { immediate: true });
function startOver() {
  target.value = props.entity ?? action.value?.entities[0] ?? "";
  inputs.value = Object.assign(Object.create(null), Object.fromEntries(properties.value.map(([name, item]) => {
    const value = item.default;
    const optionalBoolean = item.type === "boolean" && value == null && !action.value?.inputs?.required?.includes(name);
    return [name, optionalBoolean ? "" : item.type === "boolean" && !item.enum?.length ? value === true : value == null
      ? "" : typeof value === "object" ? JSON.stringify(value) : String(value)];
  })));
}
// New portal data brings new objects for the same action, which is no reason to empty its form or to
// stop waiting for the answer to a request.
const asked = computed(() => JSON.stringify([action.value?.catalogId ?? action.value?.name, action.value?.inputs]));
watch([asked, () => props.entity], startOver, { immediate: true });
watch([asked, target, inputs], () => {
  revision++;
  if (preview.value) previewInvalidated.value = true;
  preview.value = undefined;
  result.value = "";
  error.value = "";
  fieldErrors.value = {};
  busy.value = false;
  pending.value = null;
}, { deep: true });
watch([() => action.value?.catalogId ?? action.value?.name, target], () => {
  run.value = undefined;
  uncertainSubmission.value = false;
});
/** A template often has the name of its only action, so that one is chosen before any other. */
watch([() => action.value?.catalogId ?? action.value?.name, () => props.entity], () => {
  const same = action.value?.entities.find(id => words(entityLabel(props.data, id)) === words(action.value!.name));
  if (!props.entity && same) target.value = same;
}, { immediate: true });
/** Asking which template it is about, for an action that has its name, is a question with one right answer. */
const ownTarget = computed(() => workspace() && words(entityLabel(props.data, target.value)) === words(action.value?.name ?? ""));
/** A portal shows its actions as a list to compare, and each one on a page of its own: fill in, review, follow. */
const listing = computed(() => workspace() && !props.id && actions.value.length > 1 && actions.value.every(item => item.catalogId));
const onOwnPage = computed(() => workspace() && !listing.value && Boolean(action.value));
const allActions = computed(() => hrefTo("actions" + (props.entity ? "?entity=" + encodeURIComponent(props.entity) : "")));
const actionHref = (id: string) => hrefTo("action/" + encodeURIComponent(id) + (props.entity ? "?entity=" + encodeURIComponent(props.entity) : ""));
const step = computed(() => following.value ? 2 : preview.value ? 1 : 0);
const steps = ["Fill in", "Review", "Follow"];
const submitLabel = computed(() => {
  if (approval.value?.by_review) return "Open review proposal";
  if (approval.value?.required) return "Submit for approval";
  return "Run action";
});

async function requestAnother() {
  run.value = undefined;
  startOver();
  await nextTick();
  previewInvalidated.value = false;
  form.value?.querySelector<HTMLElement>("select, input, textarea, button")?.focus();
}

/** `5m` as a reader says it: "5 minutes". */
function duration(text: string) {
  const [, count, unit] = /^(\d+)([smhd])$/.exec(text) ?? [];
  const name = { s: "second", m: "minute", h: "hour", d: "day" }[unit ?? ""];
  return name ? count + " " + name + (count === "1" ? "" : "s") : text;
}

/** Back from the review to the form, which kept what was entered. */
async function changeAnswers() {
  preview.value = undefined;
  await nextTick();
  form.value?.querySelector<HTMLElement>("select, input, textarea")?.focus();
}

/** `create-service` as a reader says it: "Create service". */
function heading(name: string) {
  const spaced = words(name);
  return spaced.charAt(0).toUpperCase() + spaced.slice(1);
}

function title(item: ReportAction) {
  const source = sourceLabel(props.data, item.source) || item.portal?.name;
  return (workspace() ? heading(item.name) : item.name) + (source ? " · " + source : "");
}

function selectAction(event: Event) {
  const { value } = event.target as HTMLSelectElement;
  const id = actions.value[Number(value)]?.catalogId;
  if (id) emit("select", id);
}

function label(id: string) {
  const name = entityLabel(props.data, id);
  const original = props.data.entitySources?.[id]?.original ?? id;
  // Readers of a portal know things by name. The id helps only where two have the same one.
  if (workspace() && action.value?.entities.every(other => other === id || entityLabel(props.data, other) !== name)) return name;
  return name === original ? original : name + " · " + original;
}

function options(name: string, input: ActionInput) {
  return action.value?.choices?.[name]?.[target.value] ?? input.enum;
}

function described(name: string, input: ActionInput) {
  return [input.description && "action-hint-" + name, fieldErrors.value[name] && "action-problem-" + name].filter(Boolean).join(" ") || undefined;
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

/** Whether text meets an input's pattern. One this browser cannot read is left to the server. */
function fits(pattern: string | undefined, text: string) {
  if (!pattern) return true;
  try { return new RegExp(pattern, "u").test(text); } catch { return true; }
}

/** What to change: a value close to the reader's own that is accepted, when there is one. */
function correction(pattern: string | undefined, raw: string) {
  const close = raw.trim().toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");
  return close && close !== raw && fits(pattern, close) ? "Try “" + close + "”." : "Check it for spaces, capitals and special characters.";
}

/** Each value the action would refuse, in words, before anything is sent. */
function problems(item: ReportAction) {
  const found: Record<string, string> = {};
  for (const [name, input] of properties.value) {
    const raw = inputs.value[name];
    const called = input.title ?? name;
    if (raw === "" || raw === undefined) {
      if (item.inputs?.required?.includes(name)) found[name] = options(name, input) ? "Choose a value for " + called + "." : "Enter a value for " + called + ".";
    } else if (typeof raw === "string" && (input.type ?? "string") === "string" && !options(name, input)) {
      if (input.maxLength != null && [...raw].length > input.maxLength) found[name] = called + " can have at most " + input.maxLength + " characters. This has " + [...raw].length + ".";
      else if (!fits(input.pattern, raw)) found[name] = "“" + raw + "” does not work as the " + called.toLowerCase() + ". " + correction(input.pattern, raw);
    }
  }
  return found;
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

function show(v: unknown): string {
  if (workspace() && Array.isArray(v) && v.every(item => typeof item === "string")) return v.map(show).join(", ");
  if (workspace() && typeof v === "boolean") return v ? "Yes" : "No";
  return typeof v === "string" ? (workspace() ? entityLabel(props.data, v) : v) : JSON.stringify(v, null, 2);
}

/** People by the names the catalog gives them. The offline report keeps their ids, which its readers search for. */
function approvers(ids: unknown[]) {
  const name = (id: string) => entityLabel(props.data, id) === id ? principalLabel(id) : entityLabel(props.data, id);
  return ids.map(id => typeof id === "string" && workspace() ? anyOf(id, name) : show(id)).join(", ");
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
  if (!dispatch) {
    fieldErrors.value = problems(item);
    const [first] = Object.keys(fieldErrors.value);
    if (first !== undefined) {
      busy.value = false;
      pending.value = null;
      await nextTick();
      form.value?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
      return;
    }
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
      run.value = { ...body as object, id: body.id, state: body.state ?? "unknown" };
      sent.value = parameters;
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
    <header class="action-heading"><div>
        <a v-if="onOwnPage && actions.length > 1" class="action-back" :href="allActions">All actions</a>
        <h2>{{ onOwnPage && action ? title(action) : workspace() ? "Create and request" : "Actions" }}</h2>
      </div>
      <a v-if="request" :href="actionRunHref(undefined, entity, historyTarget)">Run history</a>
    </header>
    <div v-if="entity" class="action-target-bar">
      <p>Target <a :href="hrefTo('entity/' + encodeURIComponent(entity))">{{ label(entity) }}</a></p>
      <a v-if="!workspace()" :href="hrefTo('actions')">All actions</a><a v-else :href="hrefTo('actions')">Actions for everything</a>
    </div>
    <ActionDefinitions v-if="!actions.length && !entity && !id" :data="data" :connected="Boolean(request)" />
    <p v-else-if="!actions.length" class="sub">{{ entity ? "No actions are available for this target in the current snapshot." : "No actions are available in the current snapshot." }}</p>
    <template v-else>
      <label v-if="listing ? actions.length > 8 : actions.length > 1 && !workspace()" class="report-field">Find actions
        <input v-model="actionSearch" type="search" placeholder="Name, description, target kind or portal" :disabled="busy" />
      </label>
      <p v-if="actionSearch.trim() && !matchedActions.length" class="sub" role="status">No actions match your search.</p>
      <ul v-if="listing" class="action-list">
        <li v-for="{ item } in matchedActions" :key="item.catalogId">
          <a :href="actionHref(item.catalogId!)">{{ title(item) }}</a>
          <p v-if="item.description">{{ item.description }}</p>
          <p v-if="!item.entities.some(id => words(entityLabel(data, id)) === words(item.name))" class="sub">For {{ item.entities.length === 1 ? label(item.entities[0]!) : kindTitle(data, item.kind) }}</p>
        </li>
      </ul>
      <label v-else-if="!action || !workspace()" class="report-field">Action
        <select v-model.number="chosen" :disabled="busy" @change="selectAction">
          <option v-if="!action" :value="-1" disabled>Choose an action</option>
          <option v-else-if="!chosenInResults" :value="chosen">{{ title(action) }} (selected)</option>
          <option v-for="{ item, index } in matchedActions" :key="index" :value="index">{{ title(item) }}</option>
        </select>
      </label>
      <p v-if="!action && !listing" class="empty">This action is unavailable in this snapshot.</p>
      <component :is="workspace() ? 'div' : SectionCard" v-else-if="action && !listing" v-bind="workspace() ? {} : { title: action.name, heading: 'h3' }">
        <p v-if="action.description" class="action-description">{{ action.description }}</p>
        <ol v-if="live && workspace()" class="action-steps" aria-label="Steps">
          <li v-for="(name, at) in steps" :key="name" :aria-current="at === step ? 'step' : undefined" :data-done="at < step ? '' : undefined">{{ name }}<span v-if="at < step" class="sr"> (done)</span></li>
        </ol>
        <p v-if="live && workspace() && !step" class="sub">You see what will change, and who approves it, before anything is sent.</p>
        <p v-else-if="live && !workspace()" class="sub">Preview the target and approval policy first. Only confirmation sends the request. Follow the run to see its outcome.</p>
        <details v-if="!workspace()" class="action-config">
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
        <RunProgress v-if="following && request" :key="following.id" :request="request" :initial="following" :people="approvers"
          :run-href="actionRunHref(following.id, entity, historyTarget)" @again="requestAnother">
          <details v-if="Object.keys(sent).length" :open="Object.keys(sent).length <= 5">
            <summary>What you asked for</summary>
            <dl class="action-facts"><template v-for="(entered, name) in sent" :key="name"><dt>{{ action.inputs?.properties?.[name]?.title ?? name }}</dt><dd>{{ show(entered) }}</dd></template></dl>
          </details>
        </RunProgress>
        <form v-else v-show="!workspace() || !preview" ref="form" novalidate @submit.prevent="submit(false)">
          <fieldset :disabled="busy" class="report-action-fields">
          <label v-if="!entity && action.entities.length && (action.entities.length > 1 || !workspace()) && !ownTarget" class="report-field">{{ workspace() ? kindTitle(data, action.kind) : "Target" }}
            <select v-model="target">
              <option v-for="id in action.entities" :key="id" :value="id">{{ label(id) }}</option>
            </select>
          </label>
          <label v-for="[name, input] in properties" :key="name" class="report-field">
            {{ input.title ?? name }}<template v-if="action.inputs?.required?.includes(name)"> (required)</template>
            <small v-if="input.description" :id="'action-hint-' + name" class="sub">{{ input.description }}</small>
            <select v-if="options(name, input)" v-model="inputs[name]" :aria-invalid="fieldErrors[name] ? true : undefined" :aria-describedby="described(name, input)" :aria-required="action.inputs?.required?.includes(name) || undefined">
              <option value="">Select a value</option>
              <option v-for="option in options(name, input)" :key="String(option)" :value="String(option)">{{ option }}</option>
            </select>
            <select v-else-if="input.type === 'boolean' && input.default == null && !action.inputs?.required?.includes(name)" v-model="inputs[name]">
              <option value="">Not specified</option><option value="true">Yes</option><option value="false">No</option>
            </select>
            <input v-else-if="input.type === 'boolean'" v-model="inputs[name]" type="checkbox" />
            <textarea v-else-if="input.type === 'array' || input.type === 'object'" v-model="inputs[name] as string" :aria-invalid="fieldErrors[name] ? true : undefined" :aria-describedby="described(name, input)" :aria-required="action.inputs?.required?.includes(name) || undefined"
              :placeholder="input.type === 'array' ? '[]' : '{}'" rows="3"></textarea>
            <input v-else v-model="inputs[name]" :aria-invalid="fieldErrors[name] ? true : undefined" :aria-describedby="described(name, input)" :aria-required="action.inputs?.required?.includes(name) || undefined" :type="input.type === 'integer' || input.type === 'number' ? 'number' : 'text'"
              :step="input.type === 'integer' ? '1' : 'any'" />
            <span v-if="fieldErrors[name]" :id="'action-problem-' + name" class="action-problem">{{ fieldErrors[name] }}</span>
          </label>
          <div class="report-filters">
            <button type="submit" class="sk-button" data-variant="primary" :disabled="busy">Preview action</button>
          </div>
          </fieldset>
          <p v-if="!request" class="sub">Preview only in this report. Open the running portal to submit a request.</p>
          <p v-else-if="!live" class="sub">Preview only in this portal. Submit the request in the action's owning portal.</p>
          <p v-if="previewInvalidated" class="sub" role="status">Selection updated. Preview again to review the new request.</p>
        </form>
        <p v-if="pending && !following" role="status">{{ pending === "preview" ? "Preparing preview…" : pending === "dispatch" ? "Submitting action…" : "Checking run status…" }}</p>
        <p v-if="error" ref="requestProblem" role="alert" tabindex="-1">{{ error }}</p>
        <p v-if="uncertainSubmission">
          <a :href="actionRunHref(undefined, entity || target, action.target || target)">Check recent runs for this target</a>
        </p>
        <div v-if="!following && (result || run)" role="status">
          <h4 v-if="result" ref="receiptHeading" tabindex="-1">{{ result }}</h4>
          <p v-if="run">Run <code>{{ run.id }}</code> · Status: {{ run.state }}</p>
          <p v-if="run?.pending_approvers?.length">Awaiting approval from {{ approvers(run.pending_approvers) }}.</p>
          <p v-if="run"><a :href="actionRunHref(run.id, entity, historyTarget)">Open run details</a></p>
          <p v-if="run?.error">Run detail: {{ run.error }}</p>
        </div>
        <button v-if="run && !following" type="button" :disabled="busy" @click="checkRun">{{ pending === "status" ? "Checking status…" : "Check run status" }}</button>
        <div v-if="preview" class="action-preview" role="region" aria-labelledby="action-preview-heading">
          <h3 id="action-preview-heading" ref="previewHeading" tabindex="-1">Review request</h3>
          <p v-if="live && !busy && !run && !uncertainSubmission">Preview only. No request has been submitted yet.</p>
          <dl v-if="(preview.entity || target) && !(workspace() && !entity && (action.entities.length === 1 || ownTarget))" class="action-facts">
            <dt>Target</dt><dd>{{ label(target || preview.entity || "") }}</dd>
            <template v-if="target && preview.entity && preview.entity !== target">
              <dt>Portal execution target</dt><dd>{{ preview.entity }}</dd>
            </template>
          </dl>
          <template v-if="workspace() && preview.entered && Object.keys(preview.entered).length">
            <h4>Your answers</h4>
            <dl class="action-facts action-answers"><template v-for="(entered, name) in preview.entered" :key="name"><dt>{{ action.inputs?.properties?.[name]?.title ?? name }}</dt><dd>{{ show(entered) }}</dd></template></dl>
          </template>
          <details v-else-if="live && preview.entered && Object.keys(preview.entered).length" :open="Object.keys(preview.entered).length <= 3">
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
            <template v-if="changes.length">
              <ul><li v-for="(line, index) in changes" :key="index">{{ line }}</li></ul>
              <details><summary>Every detail of these changes</summary><ActionValues :value="preview.effects" /></details>
            </template>
            <ActionValues v-else :value="preview.effects" />
          </template>
          <p v-else-if="live && executionPreview?.executor_preview">The executor reported no changes for these inputs.</p>
          <template v-if="approval">
            <p>{{ approval.by_review ? "Approval happens on the change proposal" : approval.required ? "Approval required" : "No approval required" }}</p>
            <p v-if="approval.required && approval.approvers?.length">Approvers: {{ approvers(approval.approvers) }}</p>
          </template>
          <p v-else-if="preview.approval">Approval <code>{{ show(preview.approval) }}</code></p>
          <template v-if="executionPreview?.postcondition">
            <h4>What the portal will verify</h4>
            <template v-if="workspace()">
              <p>The portal checks the result within {{ duration(executionPreview.postcondition.within) }} and tells you if it does not hold.</p>
              <details><summary>The exact check</summary><code>{{ executionPreview.postcondition.check }}</code></details>
            </template>
            <p v-else><code>{{ executionPreview.postcondition.check }}</code> · within {{ executionPreview.postcondition.within }}</p>
          </template>
          <p v-else-if="live && executionPreview?.postcondition === null && !['change', 'seikika'].includes(executionPreview.executor ?? action.executor)" class="sub">This action defines no target condition to verify.</p>
          <p v-if="live && preview.blockers?.length" class="sub">Resolve the blockers, then request a fresh preview.</p>
          <p v-else-if="live && !preview.confirm_token" class="sub">Request a fresh preview before submitting.</p>
          <button v-if="live" type="button" class="action-submit" :disabled="busy || !preview.confirm_token || Boolean(preview.blockers?.length)" @click="submit(true)">{{ submitLabel }}</button>
          <button v-if="workspace()" type="button" class="action-change" :disabled="busy" @click="changeAnswers">Change answers</button>
        </div>
      </component>
      <slot v-if="action?.catalogId && !listing" :id="action.catalogId" />
    </template>
  </section>
</template>
