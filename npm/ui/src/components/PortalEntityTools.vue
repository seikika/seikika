<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from "vue";
import DataValue from "@seikika/ui/components/DataValue.vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import PortalPanels from "./PortalPanels.vue";
import PortalWorkloads from "./PortalWorkloads.vue";
import { usePortalApi, usePortalRequest } from "../requests";
import type { ApiResult } from "../api";
import { documentHref } from "../document-nodes";
import SignInLink from "./SignInLink.vue";

const props = defineProps<{ id: string; snapshot?: string | number | null }>();
const emit = defineEmits<{ refreshed: [] }>();
const api = usePortalApi();
const entityPath = computed(() => "/v1/entities/" + encodeURIComponent(props.id));
const { result: detail, reload } = usePortalRequest(() => "/v1/views/entity/" + encodeURIComponent(props.id));
const { result: explanation, reload: reloadExplanation } = usePortalRequest(() => entityPath.value + "/explain?field=ownership");
const { result: documents, reload: reloadDocuments } = usePortalRequest(() => entityPath.value + "/docs");
const pages = computed<{ path: string; title: string; format: string }[]>(() => documents.value?.status === 200 ? documents.value.body.items : []);
const SHOWN = 6;
const current = computed(() => detail.value?.status === 200 && detail.value.snapshot === String(props.snapshot) ? detail.value.body : null);
const restricted = computed(() => Object.entries(current.value?.scorecards ?? {})
  .map(([name, score]) => ({ name, level: (score as { level?: { redacted?: boolean } }).level }))
  .filter(score => score.level?.redacted));
const ownership = computed(() => explanation.value?.status === 200 && explanation.value.snapshot === String(props.snapshot)
  ? explanation.value.body?.authority : null);

function availability(result: ApiResult | null, label: string) {
  if (!result) return null;
  if (result.status === 200 && result.snapshot === String(props.snapshot)) return null;
  if (result.status === 200) return { text: label + " is not available for the displayed snapshot. Update the portal data and try again.", action: "update" };
  if (result.status === 401) return { text: label + " requires sign-in.", action: "sign-in" };
  if (result.status === 403) return { text: label + " is restricted for your account. Contact your portal operator if you need access.", action: "none" };
  return { text: label + " could not be loaded.", action: "retry" };
}
const detailProblem = computed(() => availability(detail.value, "Connector freshness and action access"));
const ownershipProblem = computed(() => availability(explanation.value, "Ownership explanation"));

watch(() => props.snapshot, () => { reload(); reloadExplanation(); reloadDocuments(); });

const running = ref(false);
const failed = ref(false);
const refreshes = ref(0);
const message = ref("");
let refreshController: AbortController | undefined;
async function refresh() {
  if (running.value) return;
  refreshController = new AbortController();
  const { signal } = refreshController;
  running.value = true;
  failed.value = false;
  message.value = "Asking the connectors to re-read this entity…";
  try {
    const request = await api(entityPath.value + "/refresh", { method: "POST", signal });
    if (request.status !== 202) throw new Error(request.body?.detail ?? "HTTP " + request.status);
    let snapshot: string | null = null;
    let awaitingSnapshot = false;
    for (const id of request.body.commands as string[]) {
      let command;
      for (let attempt = 0; attempt < 3; attempt++) {
        command = await api("/v1/commands/" + encodeURIComponent(id) + "?wait=30", { signal });
        if (command.status === 503 && command.body?.code === "snapshot-not-ready" && attempt < 2) {
          message.value = "Waiting for the updated snapshot…";
          await new Promise(resolve => setTimeout(resolve, 250 * (attempt + 1)));
          signal.throwIfAborted();
          continue;
        }
        if (command.status !== 200) throw new Error(command.body?.detail ?? "Could not check refresh status.");
        if (!["pending", "acked"].includes(command.body?.status)) break;
        message.value = "Refresh is still in progress…";
      }
      if (["pending", "acked"].includes(command?.body?.status)) {
        throw new Error("Refresh is still in progress. Check operations for its status.");
      }
      if (command?.body?.status === "partial") {
        emit("refreshed");
        throw new Error("Refresh returned partial results. Some data may be missing; try again or ask your portal operator.");
      }
      if (command?.body?.status !== "succeeded") throw new Error("Refresh " + (command?.body?.status ?? "failed") + ". Try again or ask your portal operator.");
      if (!command.body.snapshot) awaitingSnapshot = true;
      else snapshot = String(command.body.snapshot);
    }
    if (signal.aborted) return;
    emit("refreshed");
    message.value = awaitingSnapshot ? "Refresh completed, but the updated snapshot is not available yet. Update the portal data shortly."
      : snapshot ? "Refreshed at snapshot " + snapshot : "Refresh completed. Portal data is updating.";
  } catch (error) {
    if (!signal.aborted) {
      failed.value = true;
      message.value = (error as Error).message;
    }
  } finally {
    running.value = false;
    refreshes.value++;
  }
}
onUnmounted(() => refreshController?.abort());
</script>

<template>
  <div class="portal-entity-tools">
    <div class="portal-tools">
      <a :href="'#standard-decisions?entity=' + encodeURIComponent(id)">Review assigned standards</a>
      <button type="button" :disabled="running" :aria-busy="running" @click="refresh">Refresh</button>
      <span class="sub" :class="{ 'portal-failure': failed }" role="status">{{ message }}</span>
    </div>
    <SectionCard v-if="pages.length" title="Documentation" heading="h3">
      <ul>
        <li v-for="page in pages.slice(0, SHOWN)" :key="page.path">
          <a :href="documentHref(id, page.path)">{{ page.title }}</a>{{ " " }}<span v-if="page.format === 'openapi'" class="sub">API reference</span>
        </li>
      </ul>
      <p v-if="pages.length > SHOWN"><a :href="documentHref(id)">All {{ pages.length }} documents</a></p>
    </SectionCard>
    <div v-if="ownershipProblem" class="sub">
      <p role="status">{{ ownershipProblem.text }}</p>
      <SignInLink v-if="ownershipProblem.action === 'sign-in'" :result="explanation">Sign in to view ownership</SignInLink>
      <button v-else-if="ownershipProblem.action === 'retry'" type="button" @click="reloadExplanation">Retry ownership explanation</button>
      <button v-else-if="ownershipProblem.action === 'update'" type="button" @click="emit('refreshed')">Update portal data for ownership</button>
    </div>
    <div v-if="detailProblem" class="sub">
      <p role="status">{{ detailProblem.text }}</p>
      <SignInLink v-if="detailProblem.action === 'sign-in'" :result="detail">Sign in to view details</SignInLink>
      <button v-else-if="detailProblem.action === 'retry'" type="button" @click="reload">Retry connector details</button>
      <button v-else-if="detailProblem.action === 'update'" type="button" @click="emit('refreshed')">Update portal data for details</button>
    </div>
    <p v-if="ownership" class="sub">
      <strong>Ownership · {{ ownership.status }}</strong> {{ ownership.explanation }}
      <em v-if="ownership.fix">{{ ownership.fix }}</em>
    </p>
    <ul v-if="restricted.length">
      <li v-for="{ name, level } in restricted" :key="name">
        <a :href="'#scorecard/' + encodeURIComponent(name)">{{ name }}</a> · <DataValue :value="level" />
      </li>
    </ul>
    <details v-if="current?.actions?.length || current?.freshness?.length">
      <summary>Connector freshness and action access</summary>
      <SectionCard v-if="current.freshness?.length" title="Freshness" heading="h3">
        <ul>
          <li v-for="source in current.freshness" :key="source.connector + '/' + source.kind">{{ source.connector }}/{{ source.kind }} · {{ source.last_read ?? 'never read by a connector' }}</li>
        </ul>
      </SectionCard>
      <SectionCard v-if="current.actions?.length" title="Action access" heading="h3">
        <ul>
          <li v-for="action in current.actions" :key="action.name">
            <strong>{{ action.name }}</strong> {{ action.description }}
            <span class="sub"> · {{ action.allowed ? 'Available' : 'Needs ' + action.permission }}</span>
          </li>
        </ul>
      </SectionCard>
    </details>
    <PortalPanels :id="id" :snapshot="snapshot" :refreshes="refreshes" />
    <PortalWorkloads :id="id" :snapshot="snapshot" :refreshes="refreshes" />
  </div>
</template>
