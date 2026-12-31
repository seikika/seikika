<script setup lang="ts">
import { computed, onMounted, onUnmounted, provide, ref, watch } from "vue";
import ReportApp from "@seikika/astro-report/app";
import PortalPage from "@seikika/astro-report/portal-page";
import type { CatalogFilter, HostTab, ReportData } from "@seikika/astro-report/types";
import type { CatalogExtensionSource } from "@seikika/astro-report/extensions";
import { followSession, portalFetch, type PortalApi } from "../api";
import { portalApi, usePortalApi, usePortalRequest } from "../requests";
import { portalQuery } from "../graphql";
import { restorePortalRoute } from "../routes";
import { allExtensions, keepQuery, pageQuery } from "../bundles";
import SignInLink from "./SignInLink.vue";
import PortalStatus from "./PortalStatus.vue";
import PortalAudit from "./PortalAudit.vue";
import PortalLiveView from "./PortalLiveView.vue";
import PortalEntityTools from "./PortalEntityTools.vue";
import PortalTrend from "./PortalTrend.vue";
import PortalDecisions from "./PortalDecisions.vue";
import PortalDocs from "./PortalDocs.vue";
import PortalBanner, { type Banner } from "./PortalBanner.vue";
import PortalNotifications from "./PortalNotifications.vue";
import PortalRadar from "./PortalRadar.vue";
import PortalHome from "./PortalHome.vue";
import PortalSearch from "./PortalSearch.vue";
import PortalAccount from "./PortalAccount.vue";
import { missingReferences, titleOf } from "../catalog";
import { holdFocus } from "../focus";
import { theme } from "../theme";
import { openingTitle, rememberedPortal, rememberPortal } from "../opening";
import PortalLoading from "./PortalLoading.vue";
import PortalGitHubActions from "./PortalGitHubActions.vue";

const props = defineProps<{ initialRoute?: string; extensions?: CatalogExtensionSource }>();
const publicEntry = !/^\/(report|ops)(\/|$)/.test(location.pathname);
if (props.initialRoute === undefined) restorePortalRoute(new URL(location.href));
const api = usePortalApi();
const extensionFetch = portalFetch();
provide(portalApi, api);
const empty: ReportData = { portal: rememberedPortal() ?? "Developer portal", catalog: {}, scorecards: {}, scores: {} };
const extraViews = ["search", "docs", "operations", "standard-decisions", "github-actions", "notifications", "tech-radar", "audit-log"];
function publicReport(data: ReportData | undefined) {
  return data?.publicCatalog === true || data?.viewerMethod === "guest";
}
const readReport: PortalApi = async (path, init) => {
  if (publicEntry) {
    const catalog = await api("/v1/views/home?public_catalog=true", init);
    if ([304, 401, 403, 502, 503, 504].includes(catalog.status) ||
      (catalog.status === 200 && publicReport(catalog.body))) return catalog;
  }
  return api(path, init);
};
const { result, reload, loading, unavailable } = usePortalRequest(() => "/v1/views/report?partial=true", {
  retryUnavailable: true, request: readReport, revalidate: true,
  retainOnUnavailable: (response) => publicReport(response.body),
});
const report = computed<ReportData | undefined>(() => result.value?.status === 200 ? result.value.body : undefined);
/** When the catalog on screen was loaded, for a page that has to say how old it is. */
const loaded = ref<number>();
watch(report, data => { if (data) loaded.value = Date.now(); }, { immediate: true });
watch(() => report.value?.portal, name => { if (name) rememberPortal(name); });
const guest = computed(() => publicReport(report.value));
/** The operator's own pages and modules. The addresses are compared as text: a new report often has the same ones. */
const ownPages = computed(() => guest.value ? [] : report.value?.ui?.pages ?? []);
const modules = computed(() => (report.value?.ui?.bundles ?? []).map(bundle => bundle.module).join("\n"));
const allComponents = computed(() => allExtensions(props.extensions, modules.value.split("\n")));
const ownPage = (mode: string) => ownPages.value.find(page => "page/" + page.name === mode);
const views = computed(() => [...extraViews, ...ownPages.value.map(page => "page/" + page.name)]);
/** What the address of an own page carries. The page itself keeps what its reader chooses since. */
const pageState = ref(pageQuery(location.hash));
const guestReport = computed(() => report.value?.viewerMethod === "guest");
const hasPublicScorecards = computed(() => guestReport.value && Object.keys(report.value?.scorecards ?? {}).length > 0);
function hasGitHubActions(data: ReportData) {
  const fields = data.kinds?.Workflow?.fields;
  return Boolean(fields?.repository && fields?.audited && fields?.findings);
}
function hasRadar(data: ReportData) {
  const fields = data.kinds?.Technology?.fields;
  return Boolean(fields?.ringOrder && fields?.quadrantOrder);
}
const unread = ref({ count: 0, more: false });
const banner = ref<Banner | null>(null);
const announces = ref(false);
const inboxTick = ref(0);
/** Ask for the unread count; an answer that is not one leaves the last count in place. */
async function countUnread() {
  if (!report.value || guest.value || document.hidden) return;
  const response = await portalQuery(api, ["PortalUnread"]).catch(() => null);
  if (response?.status !== 200) return;
  unread.value = { count: response.body.unread, more: response.body.more };
  banner.value = response.body.announcement ?? null;
  announces.value = response.body.announces === true;
}
async function pollInbox() {
  const before = JSON.stringify(unread.value);
  await countUnread();
  if (before !== JSON.stringify(unread.value)) inboxTick.value++;
}
watch(() => Boolean(report.value) && !guest.value, (signedIn) => { if (signedIn) void countUnread(); });
/** Only administrators may open operations, so nobody else is offered it. The audit log can have readers of its own. */
const operates = ref(false);
const audits = ref(false);
/** Whether a requirement that this reader may see is assigned, so that there is something to decide. */
const decides = ref(false);
const rated = computed(() => Object.keys(report.value?.scorecards ?? {}).length > 0);
/** Nobody is signed out or a guest until the first answer says so: the frame does not wait for it. */
const working = computed(() => report.value ? !guest.value : result.value === null);
const tabs = computed<HostTab[] | undefined>(() => {
  if (!working.value) return;
  const data = report.value;
  const out: HostTab[] = [
    { id: "docs", label: "Documentation", group: "portal" },
    ...(!data || data.actions?.length ? [{ id: "actions", label: "Create and request", group: "portal" as const }] : []),
    { id: "notifications", label: "Notifications", group: "portal", count: unread.value.more ? unread.value.count + "+" : unread.value.count || undefined, counts: "unread" },
  ];
  if (!data) return out;
  out.push(...ownPages.value.map(page => ({ id: "page/" + page.name, label: page.title, group: "portal" as const })));
  if (hasRadar(data)) out.push({ id: "tech-radar", label: "Tech radar", group: "portal" });
  if (hasGitHubActions(data)) out.push({ id: "github-actions", label: "GitHub Actions", group: "standards" });
  if (decides.value) out.push({ id: "standard-decisions", label: "Standard decisions", group: "standards" });
  if (operates.value) out.push({ id: "operations", label: "Operations", group: "admin" });
  if (audits.value) out.push({ id: "audit-log", label: "Audit log", group: "admin" });
  return out;
});
const federation = computed(() => report.value?.federationStatus);
const query = ref("");
const newer = ref(false);
const updating = ref(false);
/** Sources with no first read yet, and sources that could not be read at all. The second is for administrators. */
const reading = ref<number>();
const unreadable = ref(0);
let giveBack: ReturnType<typeof holdFocus> | undefined;
watch(result, () => { newer.value = false; });
watch(loading, (active) => {
  if (active) return;
  updating.value = false;
  // The button that was pressed is gone, so the reader goes on in the page.
  void giveBack?.();
  giveBack = undefined;
});
function update() {
  if (updating.value) return;
  giveBack = holdFocus();
  updating.value = true;
  reload();
}
/** Whether the server has a newer catalog, and how much of it is still to come. */
async function askSnapshot() {
  const displayed = report.value;
  const next = await portalQuery(api, ["PortalStatus"]).catch(() => null);
  if (displayed !== report.value) return;
  // The session has ended. The report's own answer says so and offers to sign in.
  if (next?.status === 401 && displayed) return reload();
  if (next?.status !== 200) {
    reading.value ??= 0;
    return;
  }
  operates.value = next.body.admin === true;
  audits.value = next.body.audit === true;
  decides.value = next.body.hasAssignedStandards === true;
  const filling = Boolean(reading.value);
  reading.value = next.body.reading ?? 0;
  unreadable.value = next.body.unreadable ?? 0;
  if (!displayed?.snapshot) return;
  newer.value = next.snapshot !== String(displayed.snapshot);
  // A portal that is filling is not something to read yet, so it is not left to the reader to ask.
  if (newer.value && (filling || reading.value)) reload();
}
watch(() => Boolean(report.value) && !guest.value, (signedIn) => { if (signedIn) void askSnapshot(); });
const filterCatalog: CatalogFilter = async (kind, expression, snapshot, signal) => {
  const params = new URLSearchParams({ kind, filter: expression, fields: "id", limit: "1000" });
  if (snapshot != null) params.set("min_snapshot", String(snapshot));
  const ids = new Set<string>();
  do {
    const response = await api("/v1/entities?" + params, { signal });
    if (response.status !== 200) throw new Error(response.body?.detail ?? "Unable to filter the catalog.");
    if (response.snapshot !== String(snapshot)) {
      // The catalog moved on between the two reads. A newer report applies the filter again.
      newer.value = true;
      update();
      throw new Error("The catalog changed. Loading the newer data to apply this filter.");
    }
    for (const item of response.body.items) ids.add(item.id);
    if (!response.body.next_cursor) return ids;
    params.set("cursor", response.body.next_cursor);
  } while (!signal.aborted);
  return ids;
};

function syncSearchRoute() {
  pageState.value = pageQuery(location.hash);
  const [route, params] = location.hash.slice(1).split("?", 2);
  // The box holds the search on screen. On another page an old search would look like a filter.
  query.value = route === "search" ? new URLSearchParams(params).get("q") ?? "" : "";
}
/** A reader who opens another page gets the newest catalog. One who is still reading is asked first, so nothing moves under them. */
function refreshOnNavigation() {
  if (newer.value && !loading.value && !guest.value) reload();
}
let poll: ReturnType<typeof setInterval>;
let unfollow = () => {};
let inboxPoll: ReturnType<typeof setInterval>;
let lastReportPoll = Date.now();
onMounted(() => {
  unfollow = followSession();
  // Some pages answer before the catalog does, and an empty answer has to say that more is coming.
  void askSnapshot();
  syncSearchRoute();
  window.addEventListener("hashchange", syncSearchRoute);
  window.addEventListener("hashchange", refreshOnNavigation);
  document.addEventListener("visibilitychange", pollInbox);
  inboxPoll = setInterval(pollInbox, 30_000);
  poll = setInterval(async () => {
    const displayed = report.value;
    if (!displayed || loading.value || document.hidden) return;
    if (guest.value || federation.value?.pending) {
      const now = Date.now();
      const delay = unavailable.value || federation.value?.pending ? 10_000 : 60_000;
      if (now - lastReportPoll >= delay) {
        lastReportPoll = now;
        reload();
      }
      return;
    }
    if (displayed.snapshot) await askSnapshot();
  }, 10_000);
});
onUnmounted(() => {
  unfollow();
  clearInterval(poll);
  clearInterval(inboxPoll);
  document.removeEventListener("visibilitychange", pollInbox);
  window.removeEventListener("hashchange", syncSearchRoute);
  window.removeEventListener("hashchange", refreshOnNavigation);
});
</script>

<template>
  <ReportApp :data-theme="theme === 'system' ? undefined : theme" :host-tabs="tabs" :extensions="allComponents" :extension-fetch="extensionFetch" :data="report ?? empty" :reading="reading" :initial-route="initialRoute" :pending="!report" :extra-views="views"
    :request-action="guest ? undefined : api" :filter-catalog="guest ? undefined : filterCatalog">
    <template #tools="{ route, data }">
      <nav class="portal-tools" :class="{ 'portal-tools-pending': !result }" aria-label="Live portal">
        <PortalSearch v-if="report || !result" v-model="query" :data="data" :guest="guest" />
        <a v-if="!guest && route.mode === 'rule'" :href="'#standard-decisions?rule=' + encodeURIComponent(route.rule ?? '')">Challenge standard</a>
        <a v-if="guest && hasGitHubActions(data)" href="#github-actions?scope=" :aria-current="route.mode === 'github-actions' ? 'page' : undefined">GitHub Actions</a>
        <a v-if="hasPublicScorecards" href="#scorecards">Public scorecards</a>
        <a v-if="guest" href="/ops">Operations</a>
        <button v-if="(newer && !reading) || updating" type="button" class="sk-button" :aria-disabled="updating" @click="update">
          {{ updating ? "Updating data…" : "Newer data — update" }}
        </button>
        <PortalAccount v-if="report?.viewer" :id="report.viewer" :name="titleOf(report, report.viewer)"
          :href="Object.values(report.catalog).some(ids => ids.includes(report!.viewer!)) ? '#entity/' + encodeURIComponent(report.viewer) : undefined" />
        <SignInLink v-else-if="report || result?.status === 0" class="portal-sign-in" :result="result" />
      </nav>
      <PortalBanner v-if="banner && report && !guest" :key="banner.id" :banner="banner" @dismissed="async giveBack => { await pollInbox(); await giveBack(); }" />
      <p v-if="reading && !guest" class="portal-reading" role="status">This portal is still reading {{ reading === 1 ? "one of its sources" : reading + " of its sources" }}, so lists and counts are incomplete. The page fills in by itself.</p>
      <p v-if="unavailable" class="sub" role="status">Report refresh temporarily unavailable. Showing the last public snapshot.</p>
      <p v-else-if="federation?.pending" class="sub" role="status">{{ federation.detail }}. Local results are available.</p>
      <div v-else-if="federation" class="portal-problem" role="alert">
        <p>{{ federation.detail }}</p>
        <button type="button" :disabled="updating" @click="update">Reload portal data</button>
      </div>
    </template>
    <template #pending="{ hash }">
      <PortalLoading v-if="!result" :title="openingTitle(hash)" />
      <PortalStatus v-else :result="result" loading="" @retry="reload" />
    </template>
    <template #extra-view="{ route, data, scope }">
      <PortalDecisions v-if="route.mode === 'standard-decisions' && !guest" :scope="route.query?.entity" :rule="route.query?.rule" />
      <PortalDocs v-else-if="route.mode === 'docs' && !guest" :entity="route.query?.entity ?? ''" :data="data" :page="route.query?.page ?? ''"
        :focus="route.query?.focus ?? ''" :reading="reading" :snapshot="data.snapshot" />
      <PortalAudit v-else-if="route.mode === 'audit-log' && report && !guest" :query="{ ...route.query }" />
      <PortalPage v-else-if="ownPage(route.mode)" v-bind="ownPage(route.mode)!" :key="route.mode" :query="pageState" :fetch="extensionFetch" @query="keepQuery(ownPage(route.mode)!.name, $event)" />
      <PortalRadar v-else-if="route.mode === 'tech-radar' && !guest" :snapshot="data.snapshot" />
      <PortalNotifications v-else-if="route.mode === 'notifications' && report && !guest"
        :all="route.query?.view === 'all'" :settings="route.query?.view === 'settings'" :announce="route.query?.view === 'announce'" :announces="announces" :data="data" :tick="inboxTick" @changed="countUnread" />
      <template v-else-if="['github-actions', 'notifications', 'audit-log'].includes(route.mode) && !report">
        <PortalLoading v-if="!result" :title="openingTitle('#' + route.mode)" />
        <PortalStatus v-else :result="result" loading="" @retry="reload" />
      </template>
      <PortalGitHubActions v-else-if="route.mode === 'github-actions'" :data="data" />
      <PortalLiveView v-else :mode="route.mode" :query="route.query?.q ?? ''" :guest-report="guestReport ? data : undefined" :public-catalog="report?.publicCatalog" :projected="data" :scoped="Boolean(scope)" :reading="reading" :pending="!result" />
    </template>
    <template #entity-tools="{ id, source, snapshot }">
      <PortalEntityTools v-if="!guest && !source?.startsWith('child:')" :key="id" :id="id"
        :snapshot="snapshot" :missing="report ? missingReferences(report, id) : []" :rated="rated" :loaded="loaded"
        :titles="report?.scorecards"
        :claims="Boolean(report?.entities?.[id]?.fields.ownership)" @refreshed="reload" />
    </template>
    <template v-if="report && !guest" #history="subject">
      <PortalTrend v-bind="subject" :key="subject.scorecard ?? subject.campaign" :snapshot="report.snapshot" />
    </template>
    <template #home="{ data, summary }">
      <PortalHome :operates="operates" :reading="reading" :unreadable="unreadable" :tick="inboxTick" :data="data" :visible-entities="summary.kindOf" @update="update" />
    </template>
  </ReportApp>
</template>
