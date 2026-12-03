<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { provideCatalogRegistry } from "./extensions/context";
import type { CatalogExtensionSource } from "./extensions/contract";
import AppShell from "@seikika/ui/components/AppShell.vue";
import BrandMark from "@seikika/ui/components/BrandMark.vue";
import ScopeTree from "@seikika/ui/components/ScopeTree.vue";
import SideSheet from "@seikika/ui/components/SideSheet.vue";
import type { ScopeNode } from "@seikika/ui/scope-tree";
import { scorecardRole } from "@seikika/ui/standard-role";
import PageHeader from "@seikika/ui/components/PageHeader.vue";
import "@seikika/ui/theme.css";
import "./report.css";
import type { CatalogFilter, ReportData } from "./types";
import { aliasLevels } from "./lib/levels";
import { canonicalDetailHash, parseHash, reportRoute } from "./lib/routes";
import { registerIds } from "./lib/rings";
import { ruleTitles } from "./lib/rules";
import { campaignNamesSorted, summarize } from "./lib/summary";
import { tracksSorted } from "./lib/tracks";
import { fmt, plural } from "./lib/words";
import ReportContent from "./ReportContent.vue";
import ReportView from "./ReportView.vue";
import ReportActions from "./ReportActions.vue";
import FederationExplorer from "./FederationExplorer.vue";
import { lineage, pageMembersOf, scopeReport } from "./lib/explore";
import { hasBothRoles, roleCounts, roleScoped } from "./lib/roles";
import LifecyclePlanView from "./LifecyclePlanView.vue";
import AssessmentView from "./AssessmentView.vue";
import MetaCatalogDetails from "./MetaCatalogDetails.vue";
import { aggregateReport, entitySourceKeys, sourceLabel } from "./lib/federation";
import type { ActionRequest } from "./action-request";

/** Inputs for mounting a static report or a host-backed live view. */
interface Props {
  /** Operator-selected catalog field and layout components, scoped to this app. */
  extensions?: CatalogExtensionSource;
  /** Report snapshot and its configuration. */
  data: ReportData;
  /** Initial report route without the hash, defaulting to the browser location. */
  initialRoute?: string;
  /** Suppress the outer report header when the host renders its own. */
  embedded?: boolean;
  /** Host callback when a report action can be executed. */
  requestAction?: ActionRequest;
  /** Host-provided route names rendered through the extra-view slot. */
  extraViews?: readonly string[];
  /** Show the pending slot while the host is loading a snapshot. */
  pending?: boolean;
  /** Host callback for evaluating filters against the live catalog. */
  filterCatalog?: CatalogFilter;
}

const props = defineProps<Props>();
const requestCatalogExtensions = provideCatalogRegistry(() => props.extensions);
const hash = ref(props.initialRoute === undefined ? location.hash : "#" + props.initialRoute);
const content = ref<HTMLElement>();
const navigation = ref<HTMLElement>();
const tooltip = ref<HTMLElement>();
const tip = ref("");
const tipPosition = ref({ left: "", top: "" });
let tipTrigger: Element | undefined;
let tipTimer: ReturnType<typeof setTimeout> | undefined;
let scrollTimer: ReturnType<typeof setTimeout> | undefined;
let tabFocus = false;
let lastHash: string | undefined;

const federation = computed(() => aggregateReport(props.data));
const scope = ref("");
const storageKey = computed(() => "seikika.explore.v1:" + JSON.stringify([
  location.pathname, props.data.portalName ?? props.data.portal, props.data.viewer ?? props.data.viewerMethod ?? "offline",
]));
let remembered = { key: "", value: "" };
function setScope(value: string) {
  remembered = { key: storageKey.value, value };
  scope.value = value;
  try { localStorage.setItem(storageKey.value + ".scope", value); } catch { /* Memory remains available. */ }
}
const requested = computed(() => parseHash(hash.value, props.extraViews));
watch([federation, storageKey, () => requested.value.query?.scope, () => props.pending], ([full, key, explicit]) => {
  let value = explicit;
  if (value === undefined) {
    try { value = localStorage.getItem(key + ".scope") ?? ""; } catch { value = remembered.key === key ? remembered.value : ""; }
  }
  if (value && !Object.hasOwn(full.sources ?? {}, value) && (props.pending || full.federationStatus?.pending)) {
    remembered = { key, value };
    scope.value = "";
    return;
  }
  setScope(value && Object.hasOwn(full.sources ?? {}, value) ? value : "");
}, { immediate: true });
function chooseScope(value: string) {
  setScope(value);
  const [path, query] = location.hash.split("?");
  const params = new URLSearchParams(query);
  params.set("scope", value);
  history.replaceState(history.state, "", (path || "#overview") + "?" + params);
  hash.value = location.hash;
}
const scoped = computed(() => scopeReport(federation.value, scope.value));
// A shared detail link opens its original entity, including when a saved list scope differs.
const located = computed(() => {
  const r = requested.value;
  return r.id || r.name || r.scorecard ? federation.value : scoped.value;
});
// Standards and meta-standards have separate indexes. `#scorecards` is the standards; `?role=meta` the others.
const bothRoles = computed(() => hasBothRoles(located.value));
const indexRole = computed(() => requested.value.mode === "scorecards" && bothRoles.value
  ? (requested.value.query?.role === "meta" ? "meta" : "standard") : undefined);
const data = computed(() => indexRole.value ? roleScoped(located.value, indexRole.value) : located.value);
watch(data, data => {
  aliasLevels(data);
  ruleTitles(data);
  registerIds(Object.values(data.catalog ?? {}).flat());
}, { immediate: true, flush: "sync" });
const summary = computed(() => summarize(data.value));
const route = computed(() => {
  const value = requested.value;
  if (!data.value.publicCatalog) return reportRoute(data.value, value);
  return ["catalog", "entity"].includes(value.mode) || props.extraViews?.includes(value.mode)
    ? value : { mode: "catalog" };
});
// A deep link can fetch the reviewed bundle alongside the snapshot. Other routes wait for a real outlet.
watch(() => route.value.mode, mode => {
  if (mode === "entity") requestCatalogExtensions();
}, { immediate: true });
const actionsMode = computed(() => route.value.mode === "actions" || route.value.mode === "action");
const catalogFilter = computed(() => route.value.kind && Object.hasOwn(props.data.catalog, route.value.kind)
  ? props.filterCatalog : undefined);
const assessmentMode = computed(() => {
  const mode = route.value.mode;
  if (mode === "assessments" || mode === "assessment" || mode === "rubric" || mode === "rubrics") return mode;
});
const extra = computed(() => props.extraViews?.includes(route.value.mode));
const active = computed(() => {
  if (extra.value || props.pending) return null;
  if (assessmentMode.value) return "assessments";
  if (actionsMode.value) return "actions";
  const current = route.value;
  if (current.mode === "missing") return null;
  if (current.bare && !data.value.scorecards[current.name ?? ""]) return null;
  if (current.mode === "entity") return "catalog";
  if (current.mode === "campaign") return "campaigns";
  if (current.mode === "rule" || current.mode === "scorecard") {
    const card = located.value.scorecards[current.name ?? current.scorecard ?? ""];
    return bothRoles.value && scorecardRole(card) === "meta" ? "meta-standards" : "scorecards";
  }
  if (current.mode === "scorecards" && indexRole.value === "meta") return "meta-standards";
  return current.mode;
});
const comparisons = computed(() => Object.keys(data.value.comparisons ?? {}).length);
const levelCards = computed(() => summary.value.rows.filter(row => !row.compare).length);
interface Tab { id: string; label: string; count?: number; path?: string }
// The rail groups sections by the reader who needs them: everyone reads the summary, owners work in
// the standards, operators in the meta-standards, and the evidence backs both.
const tabGroups = computed<{ label: string; tabs: Tab[] }[]>(() => {
  const full = located.value;
  const catalog = { id: "catalog", label: "Catalog", count: summary.value.entityCount };
  if (full.publicCatalog) return [{ label: "Report", tabs: [catalog] }];
  const tracks = tracksSorted(full, summary.value).length;
  const campaigns = campaignNamesSorted(full).length;
  const roles = roleCounts(full);
  const standards: Tab[] = bothRoles.value
    ? [{ id: "scorecards", label: "Standards", count: roles.standard },
      { id: "meta-standards", label: "Meta-standards", count: roles.meta, path: "scorecards?role=meta" }]
    : [{ id: "scorecards", label: "Scorecards", count: levelCards.value }];
  return [
    { label: "Report", tabs: [
      { id: "overview", label: "Overview" },
      ...(tracks ? [{ id: "tracks", label: "Tracks", count: tracks }] : []),
      ...(campaigns || active.value === "campaigns" ? [{ id: "campaigns", label: "Campaigns", count: campaigns }] : []),
      catalog,
    ] },
    { label: bothRoles.value ? "Standards" : "Scores", tabs: standards },
    { label: "Evidence", tabs: [
      { id: "assessments", label: "Assessments" },
      ...(full.actions?.length || active.value === "actions" ? [{ id: "actions", label: "Actions", count: full.actions?.length ?? 0 }] : []),
      ...(comparisons.value ? [{ id: "compare", label: "Compare", count: comparisons.value }] : []),
    ] },
  ];
});
const tabs = computed(() => tabGroups.value.flatMap(group => group.tabs));
const portal = computed(() => data.value.portal || "Seikika report");
const showSummary = computed(() => !data.value.publicCatalog && (!data.value.sources || active.value === "overview"));
const reportSources = computed(() => Object.entries(data.value.sources ?? {}).filter(([, source]) => !source.repository));
const publication = computed(() => {
  const item = route.value.name || route.value.id || route.value.scorecard;
  const source = item && data.value.itemSources?.[item];
  return source ? { title: data.value.sources?.[source]?.title, href: "#overview?" + new URLSearchParams({ source }) } : undefined;
});
const selectedSource = computed(() => route.value.mode === "overview" ? route.value.query?.source : undefined);
const sourceList = ref<HTMLDetailsElement>();

// Scope: the federation's publication hierarchy as a tree, with the entities each source holds.
const ALL = "__all__";
const scopeNodes = computed<ScopeNode[]>(() => {
  const full = federation.value;
  const sources = full.sources ?? {};
  // Distinct entities per source and per subtree, so one seen by a parent and its child counts once.
  const own: Record<string, Set<string>> = {};
  const everything = new Set<string>();
  for (const ids of Object.values(full.catalog ?? {})) for (const id of ids) {
    everything.add(id);
    for (const key of entitySourceKeys(full, id)) (own[key] ??= new Set()).add(id);
  }
  const nodes = new Map<string, ScopeNode>(Object.entries(sources).map(([key, source]) => [key, {
    value: key, label: source.name || source.title || key,
    note: source.error ? "Unavailable" : undefined, children: [] as ScopeNode[],
  }]));
  const roots: ScopeNode[] = [];
  for (const [key, source] of Object.entries(sources)) {
    const parent = source.parent && nodes.get(source.parent);
    (parent ? parent.children! : roots).push(nodes.get(key)!);
  }
  const subtree = (node: ScopeNode): Set<string> => {
    const ids = new Set(own[node.value] ?? []);
    for (const child of node.children ?? []) for (const id of subtree(child)) ids.add(id);
    node.count = ids.size;
    return ids;
  };
  for (const root of roots) subtree(root);
  for (const node of nodes.values()) if (!node.children?.length) delete node.children;
  return [{ value: ALL, label: "Whole federation", count: everything.size, children: roots }];
});
const scopeModel = computed({
  get: () => scope.value || ALL,
  set: (value: string) => { chooseScope(value === ALL ? "" : value); scopeSheet.value = false; },
});
const scopeTitle = computed(() => scope.value ? sourceLabel(federation.value, scope.value) : "Whole federation");
const scopeSheet = ref(false);
const wide = ref(typeof matchMedia === "function" && matchMedia("(min-width: 1100px)").matches);
let wideQuery: MediaQueryList | undefined;
const onWide = (event: MediaQueryListEvent) => { wide.value = event.matches; };

// Where a detail page's item was published, as a path through the federation.
const origins = computed(() => {
  const r = route.value;
  const id = r.catalogId || r.id || r.scorecard || r.name;
  if (!id || !federation.value.sources) return [];
  const keys = entitySourceKeys(federation.value, id);
  return (keys.length ? keys : [federation.value.itemSources?.[id] ?? "local"]).map(key => ({
    key, href: "#catalog?" + new URLSearchParams({ scope: key }),
    path: lineage(federation.value, key).map(k => federation.value.sources?.[k]?.name || federation.value.sources?.[k]?.title).join(" › ") || federation.value.portal,
  }));
});

// The explorer opens in a side sheet, so the page it was opened from stays in place behind it.
const exploring = ref(false);
const explorer = ref<InstanceType<typeof FederationExplorer>>();
const pageMembers = computed(() => pageMembersOf(federation.value, route.value));
let browseOnPage: boolean | undefined;
function explore(onPage = false) {
  browseOnPage = onPage;
  exploring.value = true;
  if (explorer.value) { explorer.value.browse(onPage); browseOnPage = undefined; }
}
watch(explorer, instance => { if (instance && browseOnPage !== undefined) { instance.browse(browseOnPage); browseOnPage = undefined; } });
const exploreLabel = computed(() => "Explore " + (federation.value.sources ? "federation" : "catalog"));

function rememberScroll() {
  clearTimeout(scrollTimer);
  if (props.initialRoute === undefined) history.replaceState({ ...history.state, y: scrollY }, "");
}
function hideTip() {
  clearTimeout(tipTimer);
  tipTrigger = undefined;
  tip.value = "";
}
function onScroll() {
  hideTip();
  clearTimeout(scrollTimer);
  scrollTimer = setTimeout(rememberScroll, 200);
}
function syncHash() {
  exploring.value = false;
  clearTimeout(scrollTimer);
  hideTip();
  const current = location.hash;
  const canonical = canonicalDetailHash(data.value, current);
  if (canonical !== current) history.replaceState(history.state, "", canonical);
  hash.value = canonical;
}
function go(path: string) {
  if (props.initialRoute === undefined) location.hash = path;
  else {
    history.replaceState(null, "", "#" + path);
    syncHash();
  }
}
function selectAction(id: string) {
  const entity = route.value.query?.entity;
  go("action/" + encodeURIComponent(id) + (entity ? "?entity=" + encodeURIComponent(entity) : ""));
}
function selectTab(event: MouseEvent, tab: Tab) {
  const path = tab.path ?? tab.id;
  tabFocus = event.currentTarget === document.activeElement;
  go(path);
}
function arrow(event: KeyboardEvent) {
  const keys = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End"];
  if (!keys.includes(event.key)) return;
  const buttons = [...(navigation.value?.querySelectorAll<HTMLButtonElement>('[role="tab"]') ?? [])];
  if (!buttons.length) return;
  event.preventDefault();
  const index = buttons.findIndex(button => button === document.activeElement);
  // One roving order across the grouped tablists: up and left go back, down and right go forward.
  const change = index + (event.key === "ArrowLeft" || event.key === "ArrowUp" ? -1 : 1);
  const to = event.key === "Home" ? 0 : event.key === "End" ? buttons.length - 1 : (change + buttons.length) % buttons.length;
  tabFocus = true;
  go(tabs.value[to].path ?? tabs.value[to].id);
}
function scrollTabs() {
  const nav = navigation.value;
  if (!nav) return;
  nav.classList.toggle("more", nav.scrollLeft + nav.clientWidth < nav.scrollWidth - 4);
  nav.classList.toggle("less", nav.scrollLeft > 4);
}
async function ready() {
  await nextTick();
  const view = content.value;
  if (!view) return;
  const selected = navigation.value?.querySelector<HTMLElement>('[aria-selected="true"]');
  const headings = view.querySelectorAll<HTMLElement>("h2");
  const target = view.querySelector<HTMLElement>("[data-focus]");
  const heading = target?.querySelector<HTMLElement>("h2") ?? ((route.value.name || route.value.kind) ? headings[1] : null) ?? headings[0];
  if (props.initialRoute === undefined) document.title = heading && route.value.mode !== "overview" ? heading.textContent + " · " + portal.value : portal.value;
  if (selected && navigation.value && navigation.value.scrollWidth > navigation.value.clientWidth) {
    const nav = navigation.value;
    nav.scrollLeft += selected.getBoundingClientRect().left - nav.getBoundingClientRect().left - (nav.clientWidth - selected.offsetWidth) / 2;
  }
  scrollTabs();

  if (props.initialRoute === undefined && hash.value !== lastHash) {
    const frame = view.closest(".seikika-report");
    const y = frame?.getBoundingClientRect().top ?? 0;
    const inset = frame ? Number.parseFloat(getComputedStyle(frame).scrollMarginTop) || 0 : 0;
    const top = Math.max(0, y + scrollY - inset);
    const publicationRow = sourceList.value?.querySelector<HTMLElement>('[data-publication][aria-current="true"]');
    if (publicationRow) {
      publicationRow.focus();
    } else if (tabFocus) {
      selected?.focus({ preventScroll: true });
      scrollTo(0, top);
    } else if (heading && (lastHash !== undefined || props.embedded && hash.value)) {
      const targetTop = target ? target.getBoundingClientRect().top + scrollY - inset : top;
      // In an embedded catalog the mobile tab rows scroll with the document.
      // Enter at the report header so a kind link keeps both scope and tabs reachable.
      const mobileCatalog = props.embedded && route.value.mode === "catalog" && matchMedia("(max-width: 600px)").matches;
      scrollTo(0, mobileCatalog || targetTop - top < innerHeight * .6 ? top : targetTop - 8);
      if (lastHash !== undefined) {
        heading.tabIndex = -1;
        heading.focus({ preventScroll: true });
      }
    }
    if (lastHash !== undefined && typeof history.state?.y === "number") scrollTo(0, history.state.y);
  }
  tabFocus = false;
  lastHash = hash.value;
}
async function showTip(event: Event) {
  const trigger = (event.target as Element | null)?.closest<HTMLElement>(".basis[data-tip],abbr.gloss,a.rl[data-tip]");
  if (!trigger?.dataset.tip) return;
  clearTimeout(tipTimer);
  tipTrigger = trigger;
  tip.value = trigger.dataset.tip;
  await nextTick();
  if (!tooltip.value || tipTrigger !== trigger) return;
  const box = trigger.getBoundingClientRect();
  const { offsetWidth, offsetHeight } = tooltip.value;
  tipPosition.value = {
    left: Math.max(12, Math.min(box.left, document.documentElement.clientWidth - 12 - offsetWidth)) + "px",
    top: Math.max(8, box.bottom + offsetHeight + 4 > innerHeight ? box.top - 4 - offsetHeight : box.bottom + 4) + "px",
  };
}
function deferHide(event: Event) {
  if (tipTrigger?.contains(event.target as Node) || event.target === tooltip.value) {
    if (event.type === "focusout") hideTip();
    else if (tipTrigger !== document.activeElement) tipTimer = setTimeout(hideTip, 200);
  }
}
function keepTip() {
  clearTimeout(tipTimer);
}
function escapeTip(event: KeyboardEvent) {
  if (event.key === "Escape") hideTip();
}

watch(() => props.data, () => { if (props.initialRoute === undefined) syncHash(); }, { flush: "sync" });
watch(route, () => {
  if (actionsMode.value || extra.value) void ready();
}, { flush: "post" });
watch(() => [assessmentMode.value, route.value.id, route.value.query?.rubric], ([mode]) => {
  if (mode) void ready();
}, { flush: "post" });

onMounted(() => {
  if (props.initialRoute !== undefined) history.replaceState(null, "", "#" + props.initialRoute);
  syncHash();
  window.addEventListener("hashchange", syncHash);
  window.addEventListener("click", rememberScroll, true);
  window.addEventListener("scroll", onScroll, { passive: true, capture: true });
  window.addEventListener("keydown", escapeTip);
  if (typeof matchMedia === "function") { wideQuery = matchMedia("(min-width: 1100px)"); wide.value = wideQuery.matches; wideQuery.addEventListener("change", onWide); }
  if (assessmentMode.value || actionsMode.value || extra.value) void ready();
});
onUnmounted(() => {
  clearTimeout(scrollTimer);
  clearTimeout(tipTimer);
  window.removeEventListener("hashchange", syncHash);
  window.removeEventListener("click", rememberScroll, true);
  window.removeEventListener("scroll", onScroll, true);
  window.removeEventListener("keydown", escapeTip);
  wideQuery?.removeEventListener("change", onWide);
});
</script>

<template>
  <div class="seikika-report seikika-ui" :data-embedded="embedded ? 'true' : undefined" @mouseover="showTip" @mouseout="deferHide" @focusin="showTip" @focusout="deferHide">
    <button type="button" class="skip" @click="content?.focus()">Skip to content</button>
    <AppShell nav-label="Report sections">
      <template v-if="!embedded" #bar>
        <div class="report-brand">
          <BrandMark tone="ink" :size="26" />
          <div class="report-brand-text">
            <h1 class="report-title">{{ portal }}</h1>
            <p v-if="showSummary && !pending" class="report-bar-meta">
              {{ plural(summary.entityCount, "entity", "entities") }} · {{ plural(levelCards, "scorecard") }}{{ data.snapshot ? " · snapshot #" + data.snapshot : " · no data collected yet" }}
            </p>
          </div>
        </div>
        <div v-if="!pending" class="report-bar-actions">
          <button v-if="pageMembers?.size" type="button" class="sk-button" data-size="sm" @click="explore(true)">Explore this page's {{ plural(pageMembers.size, "entity", "entities") }}</button>
          <button type="button" class="sk-button" data-size="sm" :aria-expanded="exploring" @click="explore(false)">
            <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true" focusable="false"><path d="M1.5 1.5h4.5v4.5H1.5zm6.5 0h4.5v4.5H8zM1.5 8h4.5v4.5H1.5zm6.5 0h4.5v4.5H8z" fill="none" stroke="currentColor" stroke-width="1.3" /></svg>
            {{ exploreLabel }}
          </button>
        </div>
      </template>
      <template v-if="!pending" #nav>
        <div ref="navigation" class="modes" @keydown="arrow" @scroll="scrollTabs">
          <div v-for="group in tabGroups" :key="group.label" class="sk-rail-group">
            <p v-if="tabGroups.length > 1" :id="'rail-' + group.label" class="sk-rail-heading">{{ group.label }}</p>
            <div role="tablist" aria-orientation="vertical" :aria-label="group.label === 'Report' ? 'Report views' : group.label">
              <button v-for="tab in group.tabs" :id="'tab-' + tab.id" :key="tab.id" type="button" role="tab" class="sk-rail-item"
                :aria-selected="active === tab.id" aria-controls="report-body"
                :tabindex="active === tab.id || (!active && tab.id === tabs[0]?.id) ? 0 : -1" @click="selectTab($event, tab)">
                <span>{{ tab.label }}</span><span v-if="tab.count != null" class="count sk-badge" data-variant="count">{{ fmt(tab.count) }}</span>
              </button>
            </div>
          </div>
        </div>
        <div v-if="federation.sources" class="report-scope">
          <ScopeTree v-if="wide" v-model="scopeModel" :nodes="scopeNodes" label="Scope" />
          <button v-else type="button" class="sk-button report-scope-button" data-size="sm" @click="scopeSheet = true">
            <span class="sub">Scope</span> {{ scopeTitle }}
          </button>
        </div>
      </template>
      <component :is="embedded ? 'div' : 'main'" class="report-main" :aria-label="embedded ? undefined : portal">
        <PageHeader v-if="embedded" :title="portal" heading="h2">
          <template #meta>
            <div v-if="showSummary && !pending" class="meta">
              {{ plural(summary.entityCount, "entity", "entities") }} tracked ({{ fmt(Object.keys(summary.worst).length) }} scored) ·
              {{ plural(levelCards, "scorecard") }}
              <template v-if="comparisons"> · {{ plural(comparisons, "comparison factor") }}</template>
              {{ data.snapshot ? " · data from snapshot #" + data.snapshot : " · no data collected yet" }}
            </div>
            <div v-else-if="pending" class="pending-summary" aria-hidden="true"></div>
          </template>
          <template v-if="!pending" #actions>
            <button type="button" class="sk-button" data-size="sm" :aria-expanded="exploring" @click="explore(false)">{{ exploreLabel }}</button>
          </template>
        </PageHeader>
        <p v-if="origins.length" class="report-origin"><span class="sub">Published by</span>
          <a v-for="origin in origins" :key="origin.key" :href="origin.href">{{ origin.path }}</a>
        </p>
        <a v-if="publication" class="report-publication-link" :href="publication.href">Publication details<span class="sr"> for {{ publication.title }}</span></a>
        <slot name="tools" :route="route" />
        <details v-if="reportSources.length && showSummary && !pending" ref="sourceList" class="report-sources" :open="Boolean(selectedSource) || reportSources.length <= 3">
          <summary>Report sources ({{ reportSources.length }})</summary>
          <ul><li v-for="[key, source] in reportSources" :key="key" :data-publication="key" :aria-current="selectedSource === key ? 'true' : undefined" tabindex="-1">
            {{ sourceLabel(data, key) }}
            <code v-if="source.commit" :title="source.commit">Commit {{ source.commit.slice(0, 12) }}</code>
            <code v-else-if="source.digest">Artifact SHA-256 {{ source.digest }}</code>
            <span v-else-if="source.local && data.snapshot" class="sub"> · Report snapshot {{ data.snapshot }}</span>
            <span v-if="source.error" class="sub"> · {{ source.error }}</span>
          </li></ul>
        </details>
        <div v-if="pending" class="modes pending-modes" aria-hidden="true"></div>
        <div id="report-body" ref="content" tabindex="-1" :role="active ? 'tabpanel' : undefined" :aria-labelledby="active ? 'tab-' + active : undefined">
          <div v-if="indexRole" class="report-role-intro" :data-role="indexRole">
            <p v-if="indexRole === 'meta'"><strong>Meta-standards rate the standards themselves</strong>: whether each rule, scorecard, kind and field is tested, explained and decided. Portal operators work here. Gold means a standard is well-formed, not that the work passed. <a href="#scorecards">The standards that rate the work →</a></p>
            <p v-else><strong>Standards rate the work</strong> your teams own: crates, pages, skills, workflows. Owners work here. <a href="#scorecards?role=meta">The meta-standards that rate these standards →</a></p>
          </div>
          <LifecyclePlanView v-if="data.lifecycle && (route.mode === 'overview' || route.mode === 'assessments')" :plan="data.lifecycle" />
          <slot v-if="extra" name="extra-view" :route="route" :data="data" :scope="scope" />
          <div v-else-if="pending" class="view"><slot name="pending" /></div>
          <ReportActions v-else-if="actionsMode" :data="data" :id="route.id" :entity="route.query?.entity" :request="requestAction" @select="selectAction">
            <template #default="{ id }">
              <MetaCatalogDetails :data="data" :summary="summary" :id="id" show-scores>
                <template v-if="$slots['entity-tools']" #entity-tools="context">
                  <slot name="entity-tools" :id="context.id" :source="context.source" :snapshot="context.snapshot" />
                </template>
              </MetaCatalogDetails>
            </template>
          </ReportActions>
          <div v-else-if="assessmentMode" class="view">
            <AssessmentView :data="data" :mode="assessmentMode" :id="route.id" :filters="route.query" />
            <MetaCatalogDetails v-if="route.catalogId" :data="data" :summary="summary" :id="route.catalogId">
              <template v-if="$slots['entity-tools']" #entity-tools="context">
                <slot name="entity-tools" :id="context.id" :source="context.source" :snapshot="context.snapshot" />
              </template>
            </MetaCatalogDetails>
          </div>
          <template v-else>
            <ReportView :data="data" :summary="summary" :route="route" :filter-catalog="catalogFilter" @ready="ready">
              <template v-if="$slots['entity-tools']" #entity-tools="context">
                <slot name="entity-tools" :id="context.id" :source="context.source" :snapshot="context.snapshot" />
              </template>
            </ReportView>
            <slot v-if="route.mode === 'overview'" name="overview" :data="data" :summary="summary" />
          </template>
        </div>
      </component>
    </AppShell>
    <SideSheet v-model:open="exploring" :title="exploreLabel" description="Filter, group and compare every entity in scope. Choosing an entity opens its page.">
      <FederationExplorer ref="explorer" :data="federation" :scoped="scoped" :route="route" :storage-key="storageKey" />
    </SideSheet>
    <SideSheet v-model:open="scopeSheet" title="Scope" description="Choose which part of the federation the report lists." side="start" size="narrow">
      <ScopeTree v-model="scopeModel" :nodes="scopeNodes" label="Scope" :show-label="false" />
    </SideSheet>
    <div ref="tooltip" class="ftip" :hidden="!tip" aria-hidden="true" :style="tipPosition" @mouseenter="keepTip">{{ tip }}</div>
  </div>
</template>
