<script setup lang="ts">
/**
 * Inspect and manage decisions about individual requirements.
 * @pageId standard-decisions
 * @audience steward
 * @task resolve-exception
 * @alternative rule - The rule explains the requirement and its evidence.
 */
import { computed, onMounted, ref, watch } from "vue";
import { usePortalApi, usePortalRequest } from "../requests";
import PortalStatus from "./PortalStatus.vue";

interface Binding {
  id: string;
  scope: string;
  standard: string;
  scorecard: string;
  rule: string;
  issuer: string;
  revision: string;
}
interface Assignment {
  binding: Binding;
  actions: string[];
}
interface Case {
  caseId: string;
  assignment: Binding;
  head: string;
  stance: string;
  gate: string;
  effectiveGate: string | null;
  review: string;
  acknowledgeBy?: number | null;
  acknowledgedAt?: number | null;
  decideBy?: number | null;
  decidedAt?: number | null;
  holdUntil?: number | null;
}

const formatTime = (seconds: number) => new Date(seconds * 1000).toLocaleString();

const props = defineProps<{ decisions: ReturnType<typeof usePortalRequest>; scope?: string; scorecard?: string; rule?: string }>();
const api = usePortalApi();
const { result, reload } = props.decisions;
onMounted(() => { if (result.value && !props.decisions.loading.value) reload(); });
const assignments = computed(() => (result.value?.body?.assignments as Assignment[] ?? [])
  .filter(a => (!props.scope || props.scope === a.binding.scope)
    && (!props.rule || props.rule === a.binding.rule)
    && (!props.scorecard || (props.scorecard === a.binding.scorecard && a.actions.includes("challenge")))));
const selectedId = ref("");
watch(assignments, values => {
  if (!values.some(a => a.binding.id === selectedId.value)) selectedId.value = values[0]?.binding.id ?? "";
}, { immediate: true });
const assignment = computed(() => assignments.value.find(a => a.binding.id === selectedId.value));
const cases = computed(() => (result.value?.body?.cases as Case[] ?? [])
  .filter(c => c.assignment.id === selectedId.value));
const selectedCase = ref("");
const current = computed(() => cases.value.find(c => c.caseId === selectedCase.value));
const action = ref("");
const reason = ref("");
const evidence = ref("");
const expiry = ref("");
const message = ref("");
const busy = ref(false);
const failed = ref(false);
const showHistory = ref(false);
const history = usePortalRequest(() => current.value && showHistory.value
  ? "/v1/rebellion/" + encodeURIComponent(current.value.caseId) + "/history" : null);
const actions = computed(() => selectedCase.value && !current.value ? [] : (assignment.value?.actions ?? []).filter(a =>
  current.value ? a !== "challenge" && (a !== "hold" || current.value.assignment.revision === assignment.value?.binding.revision)
    : ["challenge", "reject"].includes(a)));
watch(actions, values => { if (!values.includes(action.value)) action.value = values[0] ?? ""; }, { immediate: true });
watch(selectedId, () => { selectedCase.value = ""; });
watch([selectedId, selectedCase], () => {
  showHistory.value = false;
  message.value = reason.value = evidence.value = expiry.value = "";
}, { flush: "sync" });

// Reuse the envelope after a lost response. Inputs and the observed head identify a single intent.
let lastSignature = "";
let lastCommand: Record<string, unknown> = {};
async function submit() {
  if (busy.value || !assignment.value || !action.value) return;
  if (!reason.value.trim()) {
    failed.value = true;
    message.value = "Enter a reason for this decision.";
    return;
  }
  const binding = assignment.value.binding;
  const fields = {
    assignment: binding.id, revision: current.value?.assignment.revision ?? binding.revision, action: action.value,
    reason: reason.value.trim(), ...(current.value && { previous: current.value.head }),
    ...(evidence.value.trim() && { evidence: evidence.value.trim() }),
    ...(action.value === "hold" && { until: Math.floor(new Date(expiry.value).getTime() / 1000) }),
  };
  const signature = JSON.stringify([selectedCase.value, fields]);
  if (signature !== lastSignature) {
    lastCommand = { ...fields, caseId: current.value?.caseId ?? crypto.randomUUID(), eventId: crypto.randomUUID() };
    lastSignature = signature;
  }
  busy.value = true;
  failed.value = false;
  message.value = "Recording decision…";
  try {
    const response = await api("/v1/rebellion", { method: "POST", body: JSON.stringify(lastCommand) });
    if (response.status !== 200) {
      failed.value = true;
      message.value = response.body?.detail ?? "Could not record the decision.";
      if (response.status === 409) {
        message.value += " Review the current case state and history before submitting again.";
        reload();
      }
      return;
    }
    selectedCase.value = response.body.caseId;
    message.value = "Decision recorded.";
    reason.value = evidence.value = "";
    lastSignature = "";
    reload();
    history.reload();
  } catch {
    failed.value = true;
    message.value = "Connection lost. Retry to check whether the decision was recorded.";
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <section class="portal-decisions" aria-labelledby="standard-decisions-heading">
    <h1 id="standard-decisions-heading">Standard decisions</h1>
    <PortalStatus v-if="result?.status !== 200" :result="result" loading="Loading assignments…" @retry="reload" />
    <p v-else-if="!assignments.length">No visible standard assignments match this scope. Ask your portal operator how to raise a concern about this requirement. You can ask about the process before sharing the details.</p>
    <template v-else-if="assignment">
      <label>Assigned requirement
        <select v-model="selectedId" :disabled="busy">
          <option v-for="a in assignments" :key="a.binding.id" :value="a.binding.id">{{ a.binding.standard }} · {{ a.binding.scope }} · {{ a.binding.id }}</option>
        </select>
      </label>
      <p>Issued by {{ assignment.binding.issuer }} · Revision <code>{{ assignment.binding.revision }}</code></p>
      <label>Case
        <select v-model="selectedCase" :disabled="busy">
          <option value="">Open a case</option>
          <option v-if="selectedCase && !current" :value="selectedCase" disabled>Selected case no longer visible</option>
          <option v-for="c in cases" :key="c.caseId" :value="c.caseId">{{ c.caseId }} · {{ c.stance }} · {{ c.review }}</option>
        </select>
      </label>
      <p v-if="selectedCase && !current" role="status">This case is no longer visible. Choose another case or ask your portal operator for access.</p>
      <template v-if="current">
        <p>Case revision <code>{{ current.assignment.revision }}</code></p>
        <p>Stance <strong>{{ current.stance }}</strong> · Effective gate <strong>{{ current.effectiveGate ?? "superseded assignment" }}</strong> · Review <strong>{{ current.review }}</strong></p>
        <p v-if="current.gate === 'held' && current.holdUntil">The hold recorded in this case expires {{ formatTime(current.holdUntil) }}.</p>
        <template v-if="['rejected', 'challenged'].includes(current.stance)">
          <p v-if="current.acknowledgeBy && !current.acknowledgedAt">Acknowledgment due {{ formatTime(current.acknowledgeBy) }}.</p>
          <p v-if="current.decideBy && !current.decidedAt">Decision due {{ formatTime(current.decideBy) }}.</p>
        </template>
        <button type="button" :aria-expanded="showHistory" @click="showHistory = !showHistory">{{ showHistory ? "Hide" : "Read" }} decision history</button>
        <template v-if="showHistory">
          <PortalStatus v-if="history.result.value?.status !== 200" :result="history.result.value" loading="Loading decision history…" @retry="history.reload" />
          <ol v-else>
            <li v-for="event in history.result.value.body.events" :key="event.command.eventId">
              <strong>{{ event.command.action }}</strong> · {{ event.actor }}
              <p>{{ event.command.reason }}</p>
              <p v-if="event.command.evidence">Evidence · {{ event.command.evidence }}</p>
            </li>
          </ol>
        </template>
      </template>
      <form v-if="actions.length" @submit.prevent="submit">
        <fieldset :disabled="busy">
          <legend>Record a decision</legend>
          <label>Action <select v-model="action"><option v-for="a in actions" :key="a" :value="a">{{ a }}</option></select></label>
          <p v-if="action === 'challenge'">Raise a defect for the adopter to review.</p>
          <template v-if="!current">
            <p>The journal records your account, reason and evidence reference. The assignment’s stewards and appeal reviewers can read them. People with access to the journal storage or a committed checkout can also read them.</p>
            <p>People who can view this assignment can see its scope and case status. Those details can also travel with published reports. If identifying yourself here could put you at risk, check your organization’s independent reporting options and their confidentiality terms before filing.</p>
          </template>
          <p v-if="action === 'reject'">Declare that your team rejects this revision for the selected scope. The current gate continues until its owner changes it.</p>
          <p v-if="['uphold','correct','narrow','replace','retire','affirm','remand'].includes(action)">Case participants can read your disposition. Put restricted supporting material in the evidence reference.</p>
          <label>Reason <textarea v-model="reason" required /></label>
          <label>Evidence reference (optional) <input v-model="evidence" /></label>
          <p>Keep sensitive material in an access-controlled store and enter only a reference suitable for the case reviewers.</p>
          <label v-if="action === 'hold'">Restore enforcement at <input v-model="expiry" required type="datetime-local" /></label>
          <button type="submit">{{ busy ? "Recording…" : "Record " + action }}</button>
        </fieldset>
      </form>
      <p v-else-if="!selectedCase">Your account cannot open a case for this assignment. Ask the portal operator about filing access or check your organization’s independent reporting options before sharing details.</p>
      <p v-if="message" role="status" :class="{ 'portal-failure': failed }">{{ message }}</p>
    </template>
  </section>
</template>
