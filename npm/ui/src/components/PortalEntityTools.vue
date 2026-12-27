<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from "vue";
import DataValue from "@seikika/ui/components/DataValue.vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import PortalPanels from "./PortalPanels.vue";
import { holdFocus } from "../focus";
import PortalWorkloads from "./PortalWorkloads.vue";
import { usePortalApi, usePortalRequest } from "../requests";
import type { ApiResult } from "../api";
import { documentHref } from "../document-nodes";
import { ago, type MissingReference } from "../catalog";
import SignInLink from "./SignInLink.vue";
import PortalChanges from "./PortalChanges.vue";

const props = defineProps<{ id: string; snapshot?: string | number | null; missing?: MissingReference[]; rated?: boolean; loaded?: number; claims?: boolean; titles?: Record<string, { title?: string | null; rules?: Record<string, { title?: string | null }> | null }> }>();
const emit = defineEmits<{ refreshed: [] }>();
const api = usePortalApi();
const entityPath = computed(() => "/v1/entities/" + encodeURIComponent(props.id));
const { result: detail, reload } = usePortalRequest(() => "/v1/views/entity/" + encodeURIComponent(props.id));
const { result: explanation, reload: reloadExplanation } = usePortalRequest(() => props.claims ? entityPath.value + "/explain?field=ownership" : null);
const { result: documents, reload: reloadDocuments } = usePortalRequest(() => entityPath.value + "/docs");
/** Requirements that somebody can raise a concern about. Most portals assign none, and the page would be empty. */
const { result: assigned } = usePortalRequest(() => props.rated ? "/v1/rebellion" : null);
const decidable = computed(() => assigned.value?.status === 200 && (assigned.value.body?.assignments as { binding: { scope: string } }[] ?? []).some(one => one.binding.scope === props.id));
const pages = computed<{ path: string; title: string; format: string }[]>(() => documents.value?.status === 200 ? documents.value.body.items : []);
const SHOWN = 6;
const current = computed(() => detail.value?.status === 200 && detail.value.snapshot === String(props.snapshot) ? detail.value.body : null);
/** Known also while the details of a newer catalog load, so that pressing Refresh does not take the button away. */
const refreshable = computed(() => detail.value?.status === 200 && Boolean(detail.value.body?.refreshable));
const restricted = computed(() => Object.entries(current.value?.scorecards ?? {})
  .map(([name, score]) => ({ name, level: (score as { level?: { redacted?: boolean } }).level }))
  .filter(score => score.level?.redacted));
const ownership = computed(() => explanation.value?.status === 200 && explanation.value.snapshot === String(props.snapshot)
  ? explanation.value.body?.authority : null);

/** The latest time a connector read this entity. Kept when the server stops answering. */
const read = ref<string>();
watch(current, shown => {
  if (shown) read.value = ((shown.freshness ?? []) as { last_read?: string | null }[]).map(source => source.last_read).filter((at): at is string => Boolean(at)).sort().pop();
}, { immediate: true });
/** What the latest reads left out. The time beside it is then of the last one that worked. */
const unread = computed(() => {
  const problems = ((current.value?.freshness ?? []) as { problem?: string | null }[]).map(source => source.problem).filter(Boolean);
  if (!problems.length) return null;
  return problems.every(problem => problem === "partial") ? "The last read left something out, so this may be out of date." : "The last read failed, so this may be out of date.";
});
const clock = (at: number) => new Date(at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
const offline = computed(() => "The portal cannot be reached. This page shows the catalog as it was " + (props.loaded ? "at " + clock(props.loaded) : "when it last answered")
  + ". Documentation and live details are missing until it answers again.");
function availability(result: ApiResult | null, label: string) {
  if (!result) return null;
  if (result.status === 200 && result.snapshot === String(props.snapshot)) return null;
  if (result.status === 200) return catchingUp.value ? null : { text: "The catalog changed since this page was loaded. Update it to see " + label.charAt(0).toLowerCase() + label.slice(1) + ".", action: "update" };
  if (result.status === 401) return { text: label + " requires sign-in.", action: "sign-in" };
  if (result.status === 403) return { text: label + " is restricted for your account. Contact your portal operator if you need access.", action: "none" };
  if (result.status === 0) return { text: offline.value, action: "retry" };
  return { text: label + " could not be loaded.", action: "retry" };
}
const detailProblem = computed(() => availability(detail.value, "Connector freshness and action access"));
// Many entities have no ownership claim to explain, and one lost connection needs one message.
const ownershipProblem = computed(() => explanation.value?.status === 404 || (explanation.value?.status === 0 && detail.value?.status === 0)
  ? null : availability(explanation.value, "Ownership explanation"));

/** The details are read after the page and can be newer. The page then catches up once by itself, before it asks the reader to. */
const catchingUp = ref(false);
let caughtUp = false;
watch(detail, result => {
  if (result?.status !== 200 || result.snapshot === String(props.snapshot)) { catchingUp.value = false; return; }
  if (caughtUp) return;
  caughtUp = catchingUp.value = true;
  emit("refreshed");
  setTimeout(() => { catchingUp.value = false; }, 3_000);
});
watch(() => props.snapshot, () => { reload(); reloadExplanation(); reloadDocuments(); });

const running = ref(false);
const failed = ref(false);
const refreshes = ref(0);
const message = ref("");
const tools = ref<HTMLElement>();
const again = ref<HTMLElement>();
let giveBack: ReturnType<typeof holdFocus> | undefined;
// The button goes away once the details are there. The focus stays with them, not at the top of the page.
watch(detail, (result) => {
  if (!result) return;
  void giveBack?.(() => again.value ?? tools.value);
  giveBack = undefined;
});
/** The page is read again with everything on it, so this says so until the newer one is there. */
const updating = ref(false);
function update() {
  giveBack = holdFocus();
  updating.value = true;
  emit("refreshed");
}
watch(detail, () => { updating.value = false; });
/** One lost connection fails every request on the page, so one button asks them all again. */
function retry() {
  giveBack = holdFocus();
  reload();
  reloadExplanation();
  reloadDocuments();
  refreshes.value++;
}
/** The catalog version that a refresh ended in, for whoever checks the page with a program. */
const refreshedTo = ref<string>();
let refreshController: AbortController | undefined;
async function refresh() {
  if (running.value) return;
  refreshController = new AbortController();
  const { signal } = refreshController;
  running.value = true;
  failed.value = false;
  message.value = "Reading this again from its sources…";
  try {
    const request = await api(entityPath.value + "/refresh", { method: "POST", signal });
    if (request.status !== 202) throw new Error(request.body?.detail ?? "HTTP " + request.status);
    let snapshot: string | null = null;
    let awaitingSnapshot = false;
    for (const id of request.body.commands as string[]) {
      let command;
      for (let attempt = 0; attempt < 3; attempt++) {
        command = await api("/v1/commands/" + encodeURIComponent(id) + "?wait=30", { signal });
        signal.throwIfAborted();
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
    refreshedTo.value = snapshot ?? undefined;
    message.value = awaitingSnapshot ? "Read again. The page shows it once the portal has worked it in."
      : "Its sources were read again. If anything changed, this page shows it in a moment.";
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
  <div ref="tools" class="portal-entity-tools" tabindex="-1">
    <div v-if="missing?.length" class="portal-notice" role="note">
      <strong>This page names {{ missing.length === 1 ? "something" : missing.length + " things" }} that {{ missing.length === 1 ? "is" : "are" }} not in the catalog</strong>
      <ul><li v-for="item in missing" :key="item.label + item.id">{{ item.label }}: <code>{{ item.id }}</code></li></ul>
      <p>{{ missing.length === 1 ? "It" : "They" }} may have been renamed or removed, or you may not have access. Correct the entity’s source file if the name is out of date.</p>
    </div>
    <div class="portal-tools">
      <span v-if="read" class="sub">Read <time :datetime="read" :title="new Date(read).toLocaleString()">{{ ago(read) }}</time></span>
      <span v-if="unread" class="sub portal-failure" role="status">{{ unread }}</span>
      <a v-if="decidable" :href="'#standard-decisions?entity=' + encodeURIComponent(id)">Review assigned standards</a>
      <button v-if="refreshable" type="button" class="sk-button" data-size="sm" :aria-disabled="running" :aria-busy="running" @click="refresh">Refresh</button>
      <span class="sub" :class="{ 'portal-failure': failed }" role="status" :data-snapshot="refreshedTo">{{ message }}</span>
    </div>
    <SectionCard v-if="pages.length" title="Documentation" heading="h3">
      <ul>
        <li v-for="page in pages.slice(0, SHOWN)" :key="page.path">
          <a :href="documentHref(id, page.path)">{{ page.title }}</a>{{ " " }}<span v-if="page.format === 'openapi'" class="sub">API reference</span>
        </li>
      </ul>
      <p v-if="pages.length > SHOWN"><a :href="documentHref(id)">All {{ pages.length }} documents</a></p>
    </SectionCard>
    <PortalChanges v-if="rated" :id="id" :snapshot="snapshot" :titles="titles" />
    <div v-if="ownershipProblem" class="sub">
      <p role="status">{{ ownershipProblem.text }}</p>
      <SignInLink v-if="ownershipProblem.action === 'sign-in'" :result="explanation">Sign in to view ownership</SignInLink>
      <button v-else-if="ownershipProblem.action === 'retry'" type="button" class="sk-button" data-size="sm" @click="reloadExplanation">Retry ownership explanation</button>
      <button v-else-if="ownershipProblem.action === 'update'" type="button" class="sk-button" data-size="sm" :aria-busy="updating" @click="update">{{ updating ? "Updating portal data…" : "Update portal data for ownership" }}</button>
    </div>
    <div v-if="detailProblem" :class="detail?.status === 0 ? 'portal-notice' : 'sub'">
      <p role="status">{{ detailProblem.text }}</p>
      <SignInLink v-if="detailProblem.action === 'sign-in'" :result="detail">Sign in to view details</SignInLink>
      <button v-else-if="detailProblem.action === 'retry'" ref="again" type="button" class="sk-button" data-size="sm" @click="retry">{{ detail?.status === 0 ? "Try again" : "Retry connector details" }}</button>
      <button v-else-if="detailProblem.action === 'update'" type="button" class="sk-button" data-size="sm" :aria-busy="updating" @click="update">{{ updating ? "Updating portal data…" : "Update portal data for details" }}</button>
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
      <summary>Where this was read from, and what you can request</summary>
      <p v-if="snapshot != null" class="sub portal-snapshot">This page shows snapshot <code>{{ snapshot }}</code> of the catalog.</p>
      <SectionCard v-if="current.freshness?.length" title="Freshness" heading="h3">
        <ul>
          <li v-for="source in current.freshness" :key="source.connector + '/' + source.kind">{{ source.connector }}/{{ source.kind }} · {{ source.last_read ? "read " + ago(source.last_read) : "never read by a connector" }}</li>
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
