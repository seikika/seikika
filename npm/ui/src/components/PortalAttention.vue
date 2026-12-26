<script setup lang="ts">
/** What waits for the reader, and what is wrong with what their teams own. When nothing is, it says what was checked. */
import { computed, ref, shallowReactive, watch } from "vue";
import type { ReportData } from "@seikika/astro-report/types";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { fromCatalog, fromInbox, fromStandards, inOrder, listed, runLink, runTitle, subjectOf, wholeInbox, type Attention, type Notice, type Waiting } from "../attention";
import { anyOf } from "@seikika/ui/entity";
import { ago, brokenEntities, titleOf } from "../catalog";
import { holdFocus } from "../focus";
import { usePortalApi, usePortalRequest } from "../requests";

const props = defineProps<{
  data: ReportData;
  /** What the reader's teams own; undefined until it is known. */
  owned?: { id: string; failing: string[]; levels: Record<string, unknown> }[];
  /** The oldest time a connector read what the teams own. */
  readAt?: string;
  operates?: boolean;
  /** Sources not read yet, and those that could not be read. */
  reading?: number;
  unreadable?: number;
  tick: number;
}>();
const api = usePortalApi();
const keep = { retryUnavailable: false, revalidate: true, retainOnUnavailable: () => true };
const LIMIT = 5;
const inbox = usePortalRequest(() => "/v1/notifications?limit=200", { ...keep, request: (path, init) => wholeInbox(api, path, init) });
const runs = usePortalRequest(() => props.data.actions?.length ? "/v1/runs?state=awaiting_approval" : null, keep);
watch(() => props.tick, () => { inbox.reload(); runs.reload(); });

const again = ref<HTMLElement>();
let giveBack: ReturnType<typeof holdFocus> | undefined;
function retry() {
  giveBack = holdFocus();
  inbox.reload();
}
watch(inbox.result, (result) => {
  if (!result) return;
  void giveBack?.(() => again.value);
  giveBack = undefined;
});

const notices = computed<Notice[] | undefined>(() => inbox.result.value?.status === 200 ? inbox.result.value.body.notifications : undefined);
const pending = computed<Waiting[]>(() => runs.result.value?.status === 200 ? runs.result.value.body.runs : []);
const waiting = computed(() => pending.value.filter(run => run.requested_by === props.data.viewer));
/** Two requests for the same action look alike until each says what it is about. Only the ones on screen are read. */
const subjects = shallowReactive<Record<string, string>>({});
const asked = new Set<string>();
const named = computed(() => [...waiting.value.slice(0, 3).map(run => run.id),
  ...(notices.value ?? []).filter(notice => notice.event === "approval" && notice.run).slice(0, LIMIT).map(notice => notice.run!)]);
watch(named, ids => {
  for (const id of ids) {
    if (asked.has(id)) continue;
    asked.add(id);
    void api("/v1/runs/" + encodeURIComponent(id)).then(({ status, body }) => {
      const subject = status === 200 ? subjectOf(props.data, body.action, body.inputs) : undefined;
      if (subject) subjects[id] = subject;
    }).catch(() => { asked.delete(id); });
  }
}, { immediate: true });
/** Older messages than were read may hold a request, so the card does not say that none waits. */
const older = computed(() => inbox.result.value?.status === 200 && inbox.result.value.body.next != null);
/** The inbox did not answer, which is not the same as an empty one. */
const unread = computed(() => Boolean(inbox.result.value) && !notices.value);
const elsewhere = computed<Attention[]>(() => {
  if (!props.operates) return [];
  const mine = new Set(props.owned?.map(entity => entity.id));
  const broken = brokenEntities(props.data).filter(entity => !mine.has(entity.id));
  return broken.length ? [{ key: "elsewhere", label: "Broken references in the catalog", href: "#operations", tag: "Portal", tone: "warning",
    detail: `${listed(broken.map(entity => entity.title))} ${broken.length === 1 ? "names" : "name"} what is not in the catalog.` }] : [];
});
const sources = computed<Attention[]>(() => props.operates && props.unreadable ? [{ key: "sources", label: props.unreadable === 1 ? "One source could not be read" : `${props.unreadable} sources could not be read`,
  href: "#operations", tag: "Portal", tone: "danger", detail: props.unreadable === 1 ? "What it would add is missing from every page. Operations names it and says what went wrong." : "What they would add is missing from every page. Operations names each one and what went wrong." }] : []);
const items = computed(() => [...sources.value, ...fromInbox(props.data, notices.value ?? [], pending.value, subjects), ...fromStandards(props.data, props.owned ?? []),
  ...fromCatalog(props.data, (props.owned ?? []).map(entity => entity.id)), ...elsewhere.value]);
const all = ref(false);
const shown = computed(() => all.value ? items.value : items.value.slice(0, LIMIT));
/** "Nothing right now" is only true once everything has been read. */
const loading = computed(() => !inbox.result.value || !props.owned || Boolean(props.reading));
function open(item: Attention, event: MouseEvent) {
  // This one leads to the table further down the same page.
  if (item.key !== "standards") return;
  const heading = document.querySelector<HTMLElement>(".portal-teams h2");
  if (!heading) return;
  event.preventDefault();
  heading.tabIndex = -1;
  heading.scrollIntoView({ block: "start" });
  heading.focus({ preventScroll: true });
}
function toResults() {
  const results = document.querySelector<HTMLElement>(".hero, .briefing");
  if (!results) return;
  results.tabIndex = -1;
  results.scrollIntoView({ block: "start" });
  results.focus({ preventScroll: true });
}
const good = computed(() => loading.value ? "" : listed(inOrder(props.data, props.owned ?? [])).replace(/^./, letter => letter.toUpperCase()));
const approvers = (run: Waiting) => listed([...new Set((run.pending_approvers ?? []).map(one => anyOf(one, id => titleOf(props.data, id))))]);
</script>

<template>
  <SectionCard title="Needs your attention" heading="h2" class="portal-attention">
    <p v-if="loading && !items.length" class="sub" role="status">{{ reading ? "Reading the sources of what your teams own…" : "Checking your requests and what your teams own…" }}</p>
    <ul v-if="items.length" class="portal-attention-list">
      <li v-for="item in shown" :key="item.key">
        <span class="sk-badge" :data-tone="item.tone">{{ item.tag }}</span>
        <div><a :href="item.href" @click="open(item, $event)">{{ item.label }}</a><p class="sub">{{ item.detail }}</p></div>
      </li>
    </ul>
    <button v-if="items.length > LIMIT" type="button" class="sk-button" data-size="sm" :aria-expanded="all" @click="all = !all">{{ all ? "Show fewer" : `Show all ${items.length}` }}</button>
    <p v-if="!loading && !items.length && !unread && !older" class="portal-attention-clear">
      <strong>Nothing right now.</strong> No request waits for your approval.
    </p>
    <p v-if="good" class="portal-attention-good"><span class="sk-badge" data-tone="success">In order</span> <span>{{ good }}.</span></p>
    <p v-if="Object.keys(data.scorecards).length && !reading" class="sub">These are your teams’ own items. <button type="button" class="link" @click="toResults">Results for the whole catalog</button> are further down.</p>
    <p v-if="readAt" class="sub">What your teams own was last read from its sources <time :datetime="readAt" :title="readAt">{{ ago(readAt) }}</time>.</p>
    <p v-if="unread" class="sub" role="status">Your requests and messages could not be read, so some may be missing here. <button ref="again" type="button" class="sk-button" data-size="sm" @click="retry">Try again</button></p>
    <p v-if="older" class="sub" role="status">Only your newest {{ notices?.length }} messages were checked. An older one may still wait for you in <a href="#notifications?view=all">Notifications</a>.</p>
    <div v-if="waiting.length" class="portal-attention-waiting">
      <h3>You are waiting for</h3>
      <ul>
        <li v-for="run in waiting.slice(0, 3)" :key="run.id"><a :href="runLink(run.id, run.entity)">{{ runTitle(data, run.action, run.entity) }}{{ subjects[run.id] ? ": " + subjects[run.id] : "" }}</a> <span class="sub">{{ approvers(run) ? approvers(run) + " to approve it" : "approval" }}<template v-if="run.started"> · asked {{ ago(run.started) }}</template></span></li>
      </ul>
      <p v-if="waiting.length > 3" class="sub"><a href="#actions?view=runs">See all {{ waiting.length }} requests</a></p>
    </div>
  </SectionCard>
</template>

<style scoped>
.portal-attention ul { list-style: none; margin: 0; padding: 0; }
.portal-attention-list > li { display: grid; grid-template-columns: 9.5rem minmax(0, 1fr); gap: 2px 16px; align-items: start; max-width: none; padding-block: 10px; border-bottom: 1px solid var(--line); overflow-wrap: anywhere; }
.portal-attention-list > li:last-child { border-bottom: 0; }
.portal-attention-list .sk-badge { justify-self: start; margin-block-start: 2px; }
.portal-attention-list a { display: inline-block; min-block-size: 24px; font-weight: 600; }
.portal-attention p { margin: 0; }
.portal-attention-good { display: grid; grid-template-columns: 9.5rem minmax(0, 1fr); gap: 2px 16px; align-items: start; max-width: none; padding-block: 10px; }
.portal-attention-good .sk-badge { justify-self: start; }
.portal-attention-list + .portal-attention-good { border-block-start: 1px solid var(--line); }
.portal-attention-waiting { margin-block-start: 12px; padding-block-start: 12px; border-block-start: 1px solid var(--line); }
.portal-attention-waiting h3 { margin: 0 0 6px; }
.portal-attention-waiting li { padding-block: 3px; max-width: none; }
@media (max-width: 600px) { .portal-attention-list > li, .portal-attention-good { grid-template-columns: minmax(0, 1fr); } }
</style>
