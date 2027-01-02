<script setup lang="ts">
import { computed, nextTick, provide, onMounted, onUnmounted, ref, watch, useSlots } from "vue";
import { historyOutlet } from "./lib/history";
import { provideCatalogRegistry } from "./extensions/context";
import type { CatalogExtensionSource } from "./extensions/contract";
import AppShell from "@seikika/ui/components/AppShell.vue";
import BrandMark from "@seikika/ui/components/BrandMark.vue";
import ScopeTree from "@seikika/ui/components/ScopeTree.vue";
import RailKinds, { type RailKind } from "./components/RailKinds.vue";
import SideSheet from "@seikika/ui/components/SideSheet.vue";
import type { ScopeNode } from "@seikika/ui/scope-tree";
import { roleForEntity, scorecardRole } from "@seikika/ui/standard-role";
import PageHeader from "@seikika/ui/components/PageHeader.vue";
import "@seikika/ui/theme.css";
import "./report.css";
import type { CatalogFilter, ReportData } from "./types";
import { aliasLevels } from "./lib/levels";
import { canonicalDetailHash, kindList, kindListPath, metaRoute, parseHash, RAIL_PARTS, reportRoute } from "./lib/routes";
import { kindGroupsOf, kindTitle, unusedMetaKinds } from "./lib/kinds";
import { configureRouting, currentRoute, go as openRoute, hrefTo, onRouteChange, replaceRoute, type Routing } from "./lib/nav";
import { registerIds } from "./lib/rings";
import { ruleTitles } from "./lib/rules";
import { campaignNamesSorted, summarize } from "./lib/summary";
import { tracksSorted } from "./lib/tracks";
import { fmt, plural } from "./lib/words";
import { routingMode } from "./lib/nav";
import FederationSummary from "./views/FederationSummary.vue";
import { directoryFirst, link } from "./lib/federation-directory";
import { provideIdentity } from "./lib/snapshot-identity";
import { shareView, type Destination } from "./lib/share-view";
import SavedViews from "./views/SavedViews.vue";
import ReportView from "./ReportView.vue";
import ReportJourneys from "./views/ReportJourneys.vue";
import ReportActions from "./ReportActions.vue";
import ActionRunView from "./ActionRunView.vue";
import FederationExplorer from "./FederationExplorer.vue";
import PublicationTrace from "./views/PublicationTrace.vue";
import { flaggedSources, publicationTrace } from "./model/subjects";
import { lineage, pageMembersOf, scopeReport } from "./lib/explore";
import { assessmentRole, campaignRole, entitySide, hasBothRoles, idsOnSide, kindsById, listSide, roleCounts, roleScoped, rubricRole, sidedSummary, sideOf, sideReport, trackRole } from "./lib/roles";
import { assessmentIndex } from "./lib/assessments";
import { modelPart, ROLE_ICON, type ModelPart } from "@seikika/ui/standard-role";
import LifecyclePlanView from "./LifecyclePlanView.vue";
import AssessmentView from "./AssessmentView.vue";
import MetaCatalogDetails from "./MetaCatalogDetails.vue";
import { aggregateReport, entitySourceKeys, sourceLabel } from "./lib/federation";
import FederalStandards from "./views/FederalStandards.vue";
import type { ActionRequest } from "./action-request";
import { catalogSide, hasStandards, modelTitle, splitCatalog, readingKey, workspaceKey, type HostTab } from "./lib/workspace";
import { readBranding, useBrandingColors } from "./lib/branding";

/** Inputs for mounting a static report or a host-backed live view. */
interface Props {
  /** Operator-selected catalog field and layout components, scoped to this app. */
  extensions?: CatalogExtensionSource;
  /** Sends an extension's requests to the host's portal as the reader. */
  extensionFetch?: typeof globalThis.fetch;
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
  /**
   * Sections the host adds to the rail. Passing them makes the app a workspace: it opens on the
   * `home` slot, and lists the portal's own model apart from the catalog.
   */
  hostTabs?: readonly HostTab[];
  /** How many of the host's sources have not been read yet. Pages then say so instead of "not found". */
  reading?: number;
  /** Hash routes (the default) or path routes under a base, for hosts that serve a page at each route. */
  routing?: Routing;
}

const props = defineProps<Props>();
provideIdentity(() => props.pending || props.requestAction || props.filterCatalog || props.extraViews?.length ||
  props.data.viewer || props.data.publicCatalog ? undefined : props.data);
const workspace = computed(() => Boolean(props.hostTabs));
provide(workspaceKey, workspace);
const slots = useSlots();
provide(historyOutlet, computed(() => slots.history));
provide(readingKey, computed(() => props.reading ?? 0));
const root = ref<HTMLElement>();
const branding = computed(() => readBranding(props.data.branding));
const brandingColors = useBrandingColors(root, branding);
const failedLogo = ref("");
const logo = computed(() => branding.value.logo !== failedLogo.value ? branding.value.logo : undefined);
const branded = computed(() => Boolean(logo.value || brandingColors.value?.["--report-brand-rule"]));
function logoFailed(event: Event) {
  failedLogo.value = (event.currentTarget as HTMLImageElement).getAttribute("src") ?? "";
}
configureRouting(props.routing);
const requestCatalogExtensions = provideCatalogRegistry(() => props.extensions, props.extensionFetch);
const hash = ref(props.initialRoute === undefined ? currentRoute() : "#" + props.initialRoute);
const content = ref<HTMLElement>();
const navigation = ref<HTMLElement>();
const sectionsButton = ref<HTMLButtonElement>();
const sectionsOpen = ref(false);
function closeSections() {
  sectionsOpen.value = false;
  sectionsButton.value?.focus({ preventScroll: true });
}
const tooltip = ref<HTMLElement>();
const tip = ref("");
const tipPosition = ref({ left: "", top: "" });
let tipTrigger: Element | undefined;
let tipTimer: ReturnType<typeof setTimeout> | undefined;
let scrollTimer: ReturnType<typeof setTimeout> | undefined;
let tabFocus = false;
let lastHash: string | undefined;
let stopRoutes: (() => void) | undefined;

const federation = computed(() => aggregateReport(props.data));
/** The host's search box stands after the whole menu, which is a long way with the Tab key. */
function toSearch() {
  root.value?.querySelector<HTMLElement>("[role=search] input")?.focus();
}
const directoryAvailable = computed(() => !props.embedded && !props.pending && !props.extensions &&
  !props.requestAction && !props.filterCatalog && !props.extraViews?.length && directoryFirst(federation.value));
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
  // A bare public directory link always describes the entire snapshot.
  if (value === undefined && directoryAvailable.value) value = "";
  if (value === undefined) {
    try { value = localStorage.getItem(key + ".scope") ?? ""; } catch { value = remembered.key === key ? remembered.value : ""; }
  }
  if (value && !Object.hasOwn(full.sources ?? {}, value) && (props.pending || full.federationStatus?.pending)) {
    remembered = { key, value };
    scope.value = "";
    return;
  }
  setScope(value && Object.hasOwn(full.sources ?? {}, value) && full.sources?.[value].standardRole !== "issuer" ? value : "");
}, { immediate: true });
function chooseScope(value: string) {
  setScope(value);
  const [path, query] = currentRoute().slice(1).split("?");
  const params = new URLSearchParams(query);
  params.set("scope", value);
  replaceRoute((path || "overview") + "?" + params);
  hash.value = currentRoute();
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
// A list page split by role, so its banner says which side the reader is on.
const listRole = computed(() => {
  const r = route.value;
  const list = ["scorecards", "tracks", "campaigns", "rubrics", "assessments"].includes(r.mode) && !r.name && !r.id || r.mode === "catalog" && !r.kind;
  return list && bothRoles.value ? listSide(r) : undefined;
});
const data = computed(() => indexRole.value ? roleScoped(located.value, indexRole.value) : located.value);
watch(data, data => {
  aliasLevels(data);
  ruleTitles(data);
  registerIds(Object.values(data.catalog ?? {}).flat());
}, { immediate: true, flush: "sync" });
// Each entity's level counts the scorecards on its own side (D01M9G81BV4VF2JAF993WB1PPG1).
const summary = computed(() => sidedSummary(data.value));
const route = computed(() => {
  const requestedRoute = requested.value;
  const value = requestedRoute.query?.view === "map" || (requestedRoute.mode === "overview" && data.value.sources)
    ? { ...requestedRoute, query: { ...requestedRoute.query, scope: scope.value } }
    : requestedRoute;
  if (!data.value.publicCatalog) return reportRoute(data.value, value);
  return ["catalog", "entity"].includes(value.mode) || props.extraViews?.includes(value.mode)
    ? value : { mode: "catalog" };
});
// Only replace the read-only surfaces. Hosts, custom pages, actions,
// model pages and the complete operator report retain their own routes.
const directoryRoute = computed(() => {
  const r = route.value;
  const meta = r.mode === "entity" && r.id && data.value.metaDetails[r.id];
  return meta && (meta.kind === "Scorecard" || meta.kind === "Rule")
    ? { ...metaRoute(data.value,r.id!,meta), query:r.query } : r;
});
const directoryPage = computed(() => {
  if (!directoryAvailable.value) return false;
  const r = directoryRoute.value;
  if (r.mode === "overview" && r.query?.view === "guide") return true;
  if (!["","practices","sources","map","full","names"].includes(r.query?.view ?? "")) return false;
  if (r.mode === "assessments") return !data.value.assessmentIds?.length;
  if (r.mode === "catalog") return !r.kind || Array.isArray(data.value.catalog[r.kind]) && data.value.catalog[r.kind].some(id => !data.value.metaDetails[id]);
  if (r.mode === "entity") return !!r.id && !!data.value.entitySources?.[r.id] && !data.value.metaDetails[r.id];
  return ["overview","scorecards","scorecard","rule"].includes(r.mode);
});
const directoryTab = computed(() => {
  const r = directoryRoute.value;
  if (r.query?.view === "guide") return "Guide";
  if (r.query?.source || ["map","sources"].includes(r.query?.view ?? "")) return "Sources";
  if (r.mode === "catalog" || r.mode === "entity") return "Catalog";
  return r.mode === "overview" && !r.query?.card && r.query?.view !== "practices" ? "Overview" : "Checks";
});
const directoryLinks = {
  Overview: link("overview"), Guide: link("overview",{view:"guide"}), Catalog: link("catalog"), Checks: link("scorecards"), Sources: link("overview",{view:"sources"}),
};
const sharing = ref(false);
const destination = ref<Destination>();
function openShare(target?: Destination) {
  destination.value = target;
  sharing.value = true;
}
if (!props.embedded) provide(shareView, openShare);
watch(hash, () => { sharing.value = false; });
const savedKey = computed(() => "seikika.saved.v1:" + JSON.stringify([routingMode(), data.value.portalName,
  data.value.portal, data.value.organization, data.value.viewer, data.value.viewerMethod, scope.value]));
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
// Which side of the report each item sits on: the work's standards, or the meta-standards that rate them.
const sides = computed(() => {
  const full = located.value;
  const kinds = kindsById(full);
  const runs = assessmentIndex(full).runs;
  return {
    kinds,
    track: (name: string) => sideOf(trackRole(full, name)),
    campaign: (name: string) => sideOf(campaignRole(full, name)),
    rubric: (id: string) => sideOf(rubricRole(full.rubrics?.[id], full.kinds)),
    run: (id: string) => {
      const run = runs.find(item => item.id === id);
      return sideOf(run ? assessmentRole(full, run, kinds) : null);
    },
    runs: runs.map(run => sideOf(assessmentRole(full, run, kinds))),
    kind: (kind: string | undefined) => catalogSide(kind, full.kinds, workspace.value),
  };
});
// Tabs on the meta side carry the same ids with a `meta-` prefix.
const split = computed(() => splitCatalog(located.value, workspace.value));
const sided = (id: string, side: string) => (id === "catalog" ? split.value : bothRoles.value) && side === "meta" ? (id === "catalog" ? "meta-catalog" : "meta-" + id) : id;
const active = computed(() => {
  const current = route.value;
  const hosted = props.hostTabs?.find(tab => tab.id === current.mode);
  if (hosted) return hosted.id;
  // The menu is there before the data, and says at once where the reader is going.
  if (props.pending && workspace.value && current.mode === "overview") return "overview";
  if (extra.value || props.pending) return null;
  const s = sides.value;
  const side = listSide(current);
  if (current.mode === "missing") return null;
  if (current.bare && !data.value.scorecards[current.name ?? ""]) return null;
  if (current.mode === "meta") return "meta";
  if (current.mode === "actions" || current.mode === "action") return "actions";
  if (current.mode === "compare") return "compare";
  if (current.mode === "assessments" || current.mode === "rubrics") return sided(current.mode, side);
  if (current.mode === "assessment") return sided("assessments", s.run(current.id ?? ""));
  if (current.mode === "rubric") return sided("rubrics", s.rubric(current.id ?? ""));
  if (current.mode === "entity") {
    // A scorecard or rule is listed with its scorecard's side, so a standard's page lights the
    // standards' Scorecards item rather than the meta-catalog.
    const kind = s.kinds[current.id ?? ""];
    if (bothRoles.value && ["scorecard", "rule"].includes(modelPart(kind, located.value.kinds) ?? "")) return sided("scorecards", sideOf(roleForEntity(located.value, current.id ?? "")));
    // A track, campaign, rubric or assessment lights its own list, on the side that holds it. A hub
    // whose children bring tracks it has none of has no such list, and lights the catalog.
    const full = located.value;
    const list = bothRoles.value && kind ? kindList(kind, full.kinds) : undefined;
    const held = list === "assessments" || Object.keys((list && full[list as "tracks" | "campaigns" | "rubrics"]) || {}).length > 0;
    return list && held ? sided(list, entitySide(full, current.id ?? "", kind) ?? "standard") : sided("catalog", s.kind(kind));
  }
  if (current.mode === "catalog") return sided("catalog", current.kind ? s.kind(current.kind) : side);
  if (current.mode === "tracks") return sided("tracks", current.name ? s.track(current.name) : side);
  if (current.mode === "campaign") return sided("campaigns", s.campaign(current.name ?? ""));
  if (current.mode === "campaigns") return sided("campaigns", side);
  if (current.mode === "rule" || current.mode === "scorecard") {
    const card = located.value.scorecards[current.name ?? current.scorecard ?? ""];
    return sided("scorecards", sideOf(scorecardRole(card)));
  }
  if (current.mode === "scorecards") return sided("scorecards", indexRole.value ?? "standard");
  return current.mode;
});
const comparisons = computed(() => Object.keys(data.value.comparisons ?? {}).length);
const levelCards = computed(() => summary.value.rows.filter(row => !row.compare).length);
// The bar counts the work: with meta-standards in the portal, the standards' scorecards and the
// work's entities, not the rules, fields and scorecards the meta-catalog holds.
const barCounts = computed(() => {
  if (!bothRoles.value) return { entities: summary.value.entityCount, scored: Object.keys(summary.value.worst).length, scorecards: levelCards.value };
  const work = summarize(sideReport(located.value, "standard"));
  return { entities: work.entityCount, scored: Object.keys(work.worst).length, scorecards: roleCounts(located.value).standard };
});
interface Tab { id: string; label: string; count?: number | string; counts?: string; path?: string; role?: "meta"; kinds?: "standard" | "meta" }
// The rail groups sections by the reader who needs them: everyone starts at the overview and the catalog,
// owners work in the standards, operators in the meta-standards, and anyone can act or compare.
const tabGroups = computed<{ label: string; tabs: Tab[] }[]>(() => {
  const full = located.value;
  const s = sides.value;
  const count = <T,>(items: T[], side: (item: T) => string, want: string) => items.filter(item => side(item) === want).length;
  const both = bothRoles.value;
  const catalogCount = (want: "standard" | "meta") => Object.keys(full.catalog ?? {}).reduce((n, kind) => n + (s.kind(kind) === want ? idsOnSide(full, kind, want).length : 0), 0);
  const catalog: Tab = { id: "catalog", label: "Catalog", count: split.value ? catalogCount("standard") : summary.value.entityCount, kinds: "standard" };
  if (full.publicCatalog) return [{ label: "Report", tabs: [catalog] }];
  const trackNames = tracksSorted(full, summary.value).map(t => t.name);
  const campaignNames = campaignNamesSorted(full);
  const rubricIds = Object.keys(full.rubrics ?? {});
  const roles = roleCounts(full);
  const side = (want: "standard" | "meta"): Tab[] => {
    const meta = want === "meta";
    const q = meta ? "?role=meta" : "";
    const id = (base: string) => sided(base, want);
    const tracks = both ? count(trackNames, s.track, want) : trackNames.length;
    const campaigns = both ? count(campaignNames, s.campaign, want) : campaignNames.length;
    const rubrics = both ? count(rubricIds, s.rubric, want) : rubricIds.length;
    const runs = both ? s.runs.filter(r => r === want).length : s.runs.length;
    const shown = (tab: Tab, keep: boolean) => keep || active.value === tab.id ? [tab] : [];
    return [
      ...(meta ? [{ id: "meta", label: "Health", path: "meta", role: "meta" as const },
        { id: "meta-catalog", label: "Catalog", count: catalogCount("meta"), path: "catalog?role=meta", role: "meta" as const, kinds: "meta" as const }] : []),
      ...shown({ id: id("tracks"), label: "Tracks", count: tracks, path: "tracks" + q }, tracks > 0),
      ...shown({ id: id("campaigns"), label: "Campaigns", count: campaigns, path: "campaigns" + q }, campaigns > 0),
      { id: id("scorecards"), label: "Scorecards", count: both ? roles[want] : levelCards.value, path: "scorecards" + q },
      ...shown({ id: id("rubrics"), label: "Rubrics", count: rubrics, path: "rubrics" + q }, rubrics > 0),
      ...shown({ id: id("assessments"), label: "Assessments", count: runs || undefined, path: "assessments" + q }, !meta || runs > 0),
    ].map(tab => meta ? { ...tab, role: "meta" as const } : tab);
  };
  const more: Tab[] = [
    ...(full.actions?.length || active.value === "actions" ? [{ id: "actions", label: "Actions", count: full.actions?.length ?? 0 }] : []),
    ...(comparisons.value ? [{ id: "compare", label: "Comparison", count: comparisons.value }] : []),
  ];
  const hosted = (group: HostTab["group"]): Tab[] => (props.hostTabs ?? []).filter(tab => tab.group === group)
    .map(({ id, label, count, counts }) => ({ id, label, count, counts }));
  if (workspace.value) {
    const standards = side("standard");
    const rated = hasStandards(full) || s.runs.length > 0 || standards.some(tab => tab.id === active.value);
    const model: Tab = { id: "meta-catalog", label: modelTitle(true), path: "catalog?role=meta", kinds: "meta" };
    return [
      { label: "Portal", tabs: [{ id: "overview", label: "Home" }, ...hosted("portal"), props.pending ? { ...catalog, count: undefined } : catalog] },
      { label: "Standards", tabs: [...rated && !props.pending ? standards : [], ...hosted("standards"), ...comparisons.value ? [{ id: "compare", label: "Comparison", count: comparisons.value }] : []] },
      ...(both ? [{ label: "Meta-standards", tabs: side("meta") }] : []),
      { label: "Administration", tabs: [...both || props.pending || !(hosted("admin").length || active.value === model.id) ? [] : [model], ...hosted("admin")] },
    ].filter(group => group.tabs.length);
  }
  return [
    { label: "Report", tabs: [{ id: "overview", label: "Overview" }, catalog] },
    { label: "Standards", tabs: side("standard") },
    ...(both ? [{ label: "Meta-standards", tabs: side("meta") }] : []),
    ...(more.length ? [{ label: "More", tabs: more }] : []),
  ];
});
const tabs = computed(() => tabGroups.value.flatMap(group => group.tabs));
const currentSection = computed(() => tabs.value.find(tab => tab.id === active.value));
// A group's tabs split after each Catalog item, so that side's kinds can sit right under it.
function segments(list: Tab[]) {
  const out: { tabs: Tab[]; kinds?: "standard" | "meta" }[] = [{ tabs: [] }];
  for (const tab of list) {
    out[out.length - 1].tabs.push(tab);
    if (tab.kinds) {
      out[out.length - 1].kinds = tab.kinds;
      out.push({ tabs: [] });
    }
  }
  return out.filter(segment => segment.tabs.length || segment.kinds);
}
// Each side's kinds by group, with their entity counts, for the rail. A kind holding a part of the
// model that has its own rail item, such as campaigns or assessments, is reached through that item
// alone, so the rail names each part once (D01M8Y7GGW77FDT9PYVJ3GN129S).
const railKinds = computed(() => {
  const full = located.value;
  const s = sides.value;
  const both = split.value;
  // Only where that item is in the rail: a hub whose children bring tracks it has none of keeps the kind.
  const own = (k: string, want: "standard" | "meta") => {
    const item = RAIL_PARTS[modelPart(k, full.kinds) as ModelPart];
    return Boolean(item) && tabs.value.some(tab => tab.id === sided(item!, want));
  };
  // The meta side also lists the platform's kinds nothing uses yet, so an operator can find them.
  const unused = unusedMetaKinds(full);
  const groupsOf = (want: "standard" | "meta") => [...kindGroupsOf(full), ...(want === "meta" && unused.length ? [{ title: "Not used yet", kinds: unused }] : [])].map(g => ({
    title: g.title,
    kinds: g.kinds.filter(k => (!both || s.kind(k) === want) && !own(k, want)).map((k): RailKind => ({
      kind: k, label: kindTitle(full, k), count: both ? idsOnSide(full, k, want).length : (full.catalog[k] || []).length,
      href: hrefTo(kindListPath(k, both ? want : undefined, full.kinds)),
    })),
  })).filter(g => g.kinds.length);
  return { standard: groupsOf("standard"), meta: groupsOf("meta") };
});
const railKind = computed(() => {
  const current = route.value;
  if (current.mode === "catalog") return current.kind;
  if (current.mode === "entity") return sides.value.kinds[current.id ?? ""];
  return undefined;
});
// The meta-standards group is closed until the reader opens it: most operators run the meta-scoring
// package as it ships and most readers never need it. It opens by itself on its own pages.
const META_OPEN_KEY = "seikika.rail.meta.v1";
// A workspace with nothing to rate has no verdict to lead with: its home is the host's alone.
const home = computed(() => workspace.value && !props.pending && route.value.mode === "overview" && !route.value.query?.view && !route.value.query?.source && !route.value.query?.card);
const homeOnly = computed(() => home.value && !hasStandards(located.value));
function savedMetaOpen() {
  try { return localStorage.getItem(META_OPEN_KEY) === "open"; } catch { return false; }
}
const metaChosen = ref(savedMetaOpen());
const metaClosedInside = ref(false);
const metaInside = computed(() => tabGroups.value.some(group => group.label === "Meta-standards" && group.tabs.some(tab => tab.id === active.value)));
watch(metaInside, inside => { if (!inside) metaClosedInside.value = false; });
const metaOpen = computed(() => metaInside.value ? !metaClosedInside.value : metaChosen.value);
// The one tab Tab reaches: the current page's, unless it is folded away in the closed meta group.
const rovingTab = computed(() => (metaInside.value && !metaOpen.value) || !active.value ? tabs.value[0]?.id : active.value);
function toggleMeta() {
  if (metaInside.value) {
    metaClosedInside.value = !metaClosedInside.value;
    return;
  }
  metaChosen.value = !metaChosen.value;
  try { localStorage.setItem(META_OPEN_KEY, metaChosen.value ? "open" : "closed"); } catch { /* The choice lasts for this page. */ }
}
const portal = computed(() => data.value.portal || "Seikika report");
const showSummary = computed(() => !data.value.publicCatalog && (!data.value.sources || active.value === "overview"));
const reportSources = computed(() => Object.entries(data.value.sources ?? {}).filter(([, source]) => !source.repository));
const publication = computed(() => {
  const item = route.value.name || route.value.id || route.value.scorecard;
  const source = item && data.value.itemSources?.[item];
  return source ? { title: data.value.sources?.[source]?.title, href: hrefTo("overview?" + new URLSearchParams({ source })) } : undefined;
});
const selectedSource = computed(() => route.value.mode === "overview" ? route.value.query?.source : undefined);
const flagged = computed(() => flaggedSources(data.value,scope.value));
const sourceList = ref<HTMLDetailsElement>();

// Scope: the federation's publication hierarchy as a tree, with the entities each source holds.
const ALL = "__all__";
const scopeNodes = computed<ScopeNode[]>(() => {
  const full = federation.value;
  const sources = Object.entries(full.sources ?? {}).filter(([, source]) => source.standardRole !== "issuer");
  // Distinct entities per source and per subtree, so one seen by a parent and its child counts once.
  const own: Record<string, Set<string>> = {};
  const everything = new Set<string>();
  for (const ids of Object.values(full.catalog ?? {})) for (const id of ids) {
    everything.add(id);
    for (const key of entitySourceKeys(full, id)) (own[key] ??= new Set()).add(id);
  }
  const nodes = new Map<string, ScopeNode>(sources.map(([key, source]) => [key, {
    value: key, label: source.name || source.title || key,
    note: source.error ? "Unavailable" : undefined, children: [] as ScopeNode[],
  }]));
  const roots: ScopeNode[] = [];
  for (const [key, source] of sources) {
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
    key, trace:publicationTrace(federation.value,key), href: hrefTo("catalog?" + new URLSearchParams({ scope: key })),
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
/** Remembers the link that leaves the page too: a reader who comes back goes on from there. */
function rememberPlace(event: Event) {
  const link = (event.target as Element | null)?.closest<HTMLAnchorElement>("a[href]");
  if (props.initialRoute === undefined && link && content.value?.contains(link)) {
    const from = link.getAttribute("href");
    const same = Array.from(content.value.querySelectorAll<HTMLElement>("a[href]")).filter(one => one.getAttribute("href") === from);
    history.replaceState({ ...history.state, from, nth: same.indexOf(link), of: same.length }, "");
  }
  rememberScroll();
}
const LEAVES = ["wheel", "touchstart", "pointerdown", "keydown"];
let stopReturning: (() => void) | undefined;
/**
 * Back to where the reader was on this page. A list may still be loading, so this tries again as the
 * page grows, until it is there, the reader moves on their own, or it has taken too long.
 */
function returnTo(y: number, from: unknown) {
  stopReturning?.();
  const view = content.value;
  if (!view) return;
  // Part of the page can still be loading, and its links with it. Another link to the same address waits its turn.
  let patient = true;
  let restored: HTMLElement | undefined;
  const place = () => {
    // A background refresh can replace the entire team panel just after
    // Back. Only retry while the reader has not moved on.
    if (restored?.isConnected) return !patient;
    const reached = document.documentElement.scrollHeight - innerHeight >= y;
    scrollTo(0, y);
    if (typeof from !== "string") return reached;
    const links = Array.from(view.querySelectorAll<HTMLElement>("a[href]")).filter(link => link.getAttribute("href") === from);
    const distance = (link: HTMLElement) => Math.abs(link.getBoundingClientRect().top - innerHeight / 2);
    // The page can link twice to the same address. With as many links as before, it is the same one.
    const { nth, of } = history.state ?? {};
    const link = links.length === of && links[nth] ? links[nth] : links.sort((a, b) => distance(a) - distance(b))[0];
    if (patient && links.length < of) return false;
    if (reached && link) {
      link.focus({ preventScroll: true });
      if (document.activeElement === link) restored = link;
    }
    return !patient && Boolean(restored?.isConnected);
  };
  if (place()) return;
  const again = () => { if (place()) stop(); };
  const observer = new ResizeObserver(again);
  // A grid that scrolls by itself mounts the reader's row without the page growing.
  const rows = new MutationObserver(again);
  rows.observe(view, { childList: true, subtree: true });
  const timer = setTimeout(stop, 30_000);
  const settle = setTimeout(() => { patient = false; again(); }, 3_000);
  function stop() {
    observer.disconnect();
    rows.disconnect();
    clearTimeout(timer);
    clearTimeout(settle);
    for (const name of LEAVES) window.removeEventListener(name, stop, true);
    stopReturning = undefined;
  }
  stopReturning = stop;
  observer.observe(view);
  for (const name of LEAVES) window.addEventListener(name, stop, { capture: true, passive: true });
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
function syncHash(navigating = true) {
  if (navigating) {
    exploring.value = false;
    clearTimeout(scrollTimer);
    hideTip();
  }
  const current = currentRoute();
  const canonical = canonicalDetailHash(data.value, current);
  if (canonical !== current) replaceRoute(canonical);
  // An in-place search may have already replaced the URL without navigating.
  if (!navigating && lastHash !== undefined && lastHash === hash.value) lastHash = canonical;
  hash.value = canonical;
}
function go(path: string) {
  if (props.initialRoute === undefined) openRoute(path);
  else {
    replaceRoute(path);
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
  // The arrow keys already opened the page, so whoever presses Enter on its tab wants to go into it.
  if (event.detail === 0 && tab.id === active.value && tabFocus) {
    const heading = content.value?.querySelector<HTMLElement>("h2") ?? content.value;
    if (heading && heading.tabIndex < 0) heading.tabIndex = -1;
    heading?.focus();
    tabFocus = false;
    return;
  }
  // Arrow keys keep the tab strip open. Activating a tab returns the space to the report.
  if (sectionsButton.value?.getClientRects().length) {
    tabFocus = false;
    closeSections();
  }
  go(path);
}
function arrow(event: KeyboardEvent) {
  const keys = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End"];
  // Only the tabs rove; the kinds list and its filter below them keep their own keys.
  if (!keys.includes(event.key) || !(event.target instanceof HTMLElement) || event.target.getAttribute("role") !== "tab") return;
  if (!wide.value && (event.key === "ArrowUp" || event.key === "ArrowDown")) return;
  // A collapsed group's tabs are out of the order until the reader opens it.
  const buttons = [...(navigation.value?.querySelectorAll<HTMLButtonElement>('[role="tab"]') ?? [])].filter(button => button.getClientRects().length);
  if (!buttons.length) return;
  event.preventDefault();
  const index = buttons.findIndex(button => button === document.activeElement);
  // One roving order across the grouped tablists: up and left go back, down and right go forward.
  const change = index + (event.key === "ArrowLeft" || event.key === "ArrowUp" ? -1 : 1);
  const to = event.key === "Home" ? 0 : event.key === "End" ? buttons.length - 1 : (change + buttons.length) % buttons.length;
  const tab = tabs.value.find(item => "tab-" + item.id === buttons[to].id);
  if (!tab) return;
  tabFocus = true;
  go(tab.path ?? tab.id);
}
async function ready() {
  await nextTick();
  const view = content.value;
  if (!view) return;
  const selected = navigation.value?.querySelector<HTMLElement>('[aria-selected="true"]');
  const headings = view.querySelectorAll<HTMLElement>("h2");
  const target = view.querySelector<HTMLElement>("[data-focus]");
  const heading = target?.querySelector<HTMLElement>("h2") ?? ((route.value.name || route.value.kind) ? headings[1] : null) ?? headings[0];
  if (props.initialRoute === undefined) document.title = heading && (directoryPage.value || route.value.mode !== "overview") ? heading.textContent + " · " + portal.value : portal.value;
  if (props.initialRoute === undefined && hash.value !== lastHash) {
    const frame = view.closest(".seikika-report");
    const y = frame?.getBoundingClientRect().top ?? 0;
    const inset = frame ? Number.parseFloat(getComputedStyle(frame).scrollMarginTop) || 0 : 0;
    const top = Math.max(0, y + scrollY - inset);
    const publicationRow = (sourceList.value ?? view).querySelector<HTMLElement>('[data-publication][aria-current="true"]');
    const section = directoryPage.value && route.value.mode === "entity" && route.value.query?.evidence
      ? Array.from(view.querySelectorAll<HTMLElement>("[data-record-section]"))
        .find(node => node.dataset.recordSection === route.value.query?.evidence) : undefined;
    if (section) {
      section.focus({ preventScroll: true });
      section.scrollIntoView({ block: "start" });
    } else if (publicationRow) {
      publicationRow.focus({ preventScroll:true });
      scrollTo(0,top);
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
    } else if (lastHash !== undefined && document.activeElement === document.body) {
      // The link that was followed is gone, and a page without a heading has nothing better to continue at.
      view.focus({ preventScroll: true });
    }
    stopReturning?.();
    if (!section && lastHash !== undefined && typeof history.state?.y === "number") returnTo(history.state.y, history.state.from);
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

watch(() => props.data, () => { if (props.initialRoute === undefined) syncHash(false); }, { flush: "sync" });
watch(route, () => {
  if (directoryPage.value || actionsMode.value || extra.value || homeOnly.value) void ready();
}, { flush: "post" });
// A host's home comes with the data, after this was mounted. Without this the first link that is followed loses the focus.
watch(homeOnly, only => { if (only) void ready(); }, { flush: "post" });
watch(() => [assessmentMode.value, route.value.id, route.value.query?.rubric], ([mode]) => {
  if (mode) void ready();
}, { flush: "post" });

onMounted(() => {
  if (props.initialRoute !== undefined) replaceRoute(props.initialRoute);
  syncHash();
  stopRoutes = onRouteChange(() => syncHash());
  window.addEventListener("click", rememberPlace, true);
  window.addEventListener("scroll", onScroll, { passive: true, capture: true });
  window.addEventListener("keydown", escapeTip);
  if (typeof matchMedia === "function") { wideQuery = matchMedia("(min-width: 1100px)"); wide.value = wideQuery.matches; wideQuery.addEventListener("change", onWide); }
  if (directoryPage.value || assessmentMode.value || actionsMode.value || extra.value || homeOnly.value) void ready();
});
onUnmounted(() => {
  clearTimeout(scrollTimer);
  clearTimeout(tipTimer);
  stopRoutes?.();
  stopReturning?.();
  window.removeEventListener("click", rememberPlace, true);
  window.removeEventListener("scroll", onScroll, true);
  window.removeEventListener("keydown", escapeTip);
  wideQuery?.removeEventListener("change", onWide);
});
</script>

<template>
  <div ref="root" class="seikika-report seikika-ui" :data-embedded="embedded ? 'true' : undefined"
    :data-branded="branded ? '' : undefined" :data-workspace="workspace ? '' : undefined" data-print-theme="light"
    :data-brand-accent="brandingColors?.['--report-brand-marker'] ? '' : undefined" :style="brandingColors"
    @mouseover="showTip" @mouseout="deferHide" @focusin="showTip" @focusout="deferHide">
    <button type="button" class="skip" @click="content?.focus()">Skip to content</button>
    <button v-if="workspace" type="button" class="skip" @click="toSearch">Skip to search</button>
    <div v-if="directoryPage" class="fd-shell">
      <header>
        <div class="fd-mast">
          <a :href="directoryLinks.Overview">
            <img v-if="logo" :src="logo" alt="" @error="logoFailed">
            <BrandMark v-else tone="ink" :size="26" />
            <h1>{{ portal }}</h1>
          </a>
          <nav aria-label="Report sections">
            <a v-for="(href,name) in directoryLinks" :key="name" :href="href" :aria-current="directoryTab === name ? 'page' : undefined">{{ name }}</a>
            <button aria-haspopup="dialog" type="button" @click="openShare()">Share</button>
          </nav>
        </div>
      </header>
      <main id="report-body" ref="content" tabindex="-1">
        <p v-if="!pending && !selectedSource && !route.query?.view && !origins.length &&
          ['overview','scorecards'].includes(route.mode) && flagged.length" class="report-origin">
          {{ plural(flagged.length,'publication') }} affected by stale data or refresh issues.
          <a :href="link('overview',{view:'sources',scope})">Inspect sources →</a>
        </p>
        <slot name="tools" :route="route" :detail="directoryRoute" :data="data" />
        <div v-if="route.mode === 'assessments'" class="fd">
          <h2>No assessments published</h2>
          <p>This snapshot reports check results. It includes no separate assessment runs.</p>
          <a :href="directoryLinks.Checks">Browse checks</a>
        </div>
        <FederationSummary v-else :data="data" :route="directoryRoute" :query="directoryRoute.query" />
        <slot v-if="route.mode === 'overview'" name="overview" :data="data" :summary="summary" />
      </main>
      <footer>
        <details>
          <summary>Advanced tools</summary>
          <p>Include scorecards and rules as entities in the catalog.</p>
          <button type="button" class="sk-button" @click="explore(false)">{{ exploreLabel }}</button>
          <a :href="hrefTo((hash.slice(1).split('?')[0] || 'overview') + '?view=classic')">Original report layout</a>
        </details>
      </footer>
    </div>
    <AppShell v-else nav-label="Report sections">
      <template v-if="!embedded" #bar>
        <header class="report-brand">
          <span v-if="logo" class="report-logo"><img :key="logo" :src="logo" alt="" @error="logoFailed" /></span>
          <BrandMark v-else tone="ink" :size="26" />
          <div class="report-brand-text">
            <h1 class="report-title">{{ portal }}</h1>
            <p v-if="showSummary && !pending && !workspace" class="report-bar-meta">
              {{ plural(barCounts.entities, "entity", "entities") }} · {{ plural(barCounts.scorecards, "scorecard") }}{{ data.snapshot ? " · snapshot #" + data.snapshot : " · no data collected yet" }}
            </p>
          </div>
        </header>
        <div v-if="!pending" class="report-bar-actions">
          <button v-if="!data.publicCatalog && !actionsMode && !extra" type="button" aria-haspopup="dialog" class="sk-button" data-size="sm" @click="openShare()">Share</button>
          <button v-if="pageMembers?.size" type="button" class="sk-button report-explore-page" data-size="sm" @click="explore(true)">Explore this page's {{ plural(pageMembers.size, "entity", "entities") }}</button>
          <button type="button" class="sk-button" data-size="sm" :aria-expanded="exploring" @click="explore(false)">
            <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true" focusable="false"><path d="M1.5 1.5h4.5v4.5H1.5zm6.5 0h4.5v4.5H8zM1.5 8h4.5v4.5H1.5zm6.5 0h4.5v4.5H8z" fill="none" stroke="currentColor" stroke-width="1.3" /></svg>
            {{ exploreLabel }}
          </button>
        </div>
      </template>
      <template v-if="!pending || workspace" #nav>
        <button v-if="tabs.length > 1" ref="sectionsButton" type="button" class="section-picker sk-button"
          :aria-expanded="sectionsOpen" aria-controls="report-sections" @click="sectionsOpen = !sectionsOpen"
          @keydown.esc="closeSections">
          <strong>{{ metaInside ? "Meta · " : "" }}{{ route.mode === 'overview' && route.query?.view === 'guide' ? 'Software guide' :
            route.mode === 'overview' && route.query?.view === 'standards' ? 'Review standards' :
            actionsMode && !workspace ? 'Actions' : currentSection?.label ?? (workspace ? "Menu" : "Report") }}</strong>
          <span>All sections <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
            <path d="m3 5 4 4 4-4" fill="none" stroke="currentColor" stroke-width="1.6" />
          </svg></span>
        </button>
        <div id="report-sections" ref="navigation" class="modes" @keydown="arrow" @keydown.esc="sectionsOpen && closeSections()">
          <div v-for="group in tabGroups" :key="group.label" class="sk-rail-group" :data-role="group.label === 'Meta-standards' ? 'meta' : undefined"
            :data-collapsed="group.label === 'Meta-standards' && !metaOpen ? '' : undefined">
            <p v-if="group.label === 'Meta-standards' && tabGroups.length > 1" :id="'rail-' + group.label" class="sk-rail-heading">
              <button type="button" class="rail-group-toggle" :aria-expanded="metaOpen" aria-controls="rail-meta-body" @click="toggleMeta">
                <svg class="rail-role" width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><rect v-bind="ROLE_ICON.meta[0].attrs" /><path v-bind="ROLE_ICON.meta[1].attrs" /></svg>
                <span>{{ group.label }}</span>
                <svg class="rail-group-chev" width="12" height="12" viewBox="0 0 12 12" aria-hidden="true" focusable="false"><path d="M4 2.5 7.5 6 4 9.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" /></svg>
              </button>
            </p>
            <p v-else-if="tabGroups.length > 1" :id="'rail-' + group.label" class="sk-rail-heading">{{ group.label }}</p>
            <div :id="group.label === 'Meta-standards' ? 'rail-meta-body' : undefined" class="rail-group-body">
            <template v-for="(segment, si) in segments(group.tabs)" :key="si">
              <div v-if="segment.tabs.length" role="tablist" :aria-orientation="wide ? 'vertical' : 'horizontal'" :aria-label="(group.label === 'Report' ? 'Report views' : group.label === 'Portal' ? 'Portal sections' : group.label) + (si ? ', continued' : '')">
                <button v-for="tab in segment.tabs" :id="'tab-' + tab.id" :key="tab.id" type="button" role="tab" class="sk-rail-item"
                  :data-kinds="tab.kinds && railKinds[tab.kinds].length ? '' : undefined"
                  :aria-selected="active === tab.id" aria-controls="report-body"
                  :tabindex="tab.id === rovingTab ? 0 : -1" @click="selectTab($event, tab)">
                  <span><span v-if="tab.role === 'meta'" class="sr">Meta-standard </span>{{ tab.label }}</span><span v-if="tab.count != null" class="count sk-badge" data-variant="count">{{ typeof tab.count === "number" ? fmt(tab.count) : tab.count }}</span><span v-if="tab.counts && tab.count != null" class="sr">{{ tab.counts }}</span>
                </button>
              </div>
              <RailKinds v-if="segment.kinds && !pending" :groups="railKinds[segment.kinds]" :current="railKind"
                :inside="active === (segment.kinds === 'meta' ? 'meta-catalog' : 'catalog')" :default-open="segment.kinds !== 'meta'"
                :storage-key="'seikika.rail.kinds.v2:' + segment.kinds" :label="segment.kinds === 'meta' ? (workspace ? modelTitle(true) + ' kinds' : 'Meta-catalog kinds') : 'Catalog kinds'" />
            </template>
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
              {{ plural(barCounts.entities, "entity", "entities") }} tracked ({{ fmt(barCounts.scored) }} scored) ·
              {{ plural(barCounts.scorecards, "scorecard") }}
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
        <template v-for="origin in origins" :key="origin.key">
          <PublicationTrace v-if="origin.trace.hops.length" :trace="origin.trace" />
        </template>
        <a v-if="publication" class="report-publication-link" :href="publication.href">Publication details<span class="sr"> for {{ publication.title }}</span></a>
        <a v-if="directoryAvailable" :href="directoryLinks.Overview">← Federation overview</a>
        <p v-if="!pending && !selectedSource && !route.query?.view && !origins.length &&
          ['overview','scorecards'].includes(route.mode) && flagged.length" class="report-origin">
          {{ plural(flagged.length,'publication') }} affected by stale data or refresh issues.
          <a :href="link('overview',{view:'sources',scope})">Inspect sources →</a>
        </p>
        <slot name="tools" :route="route" :detail="directoryRoute" :data="data" />
        <details v-if="reportSources.length && showSummary && !pending && !(selectedSource && data.publishedCards)" ref="sourceList" class="report-sources" :open="Boolean(selectedSource) || (wide && reportSources.length <= 3)">
          <summary>Report sources ({{ reportSources.length }})</summary>
          <ul><li v-for="[key, source] in reportSources" :key="key" :data-publication="key" :aria-current="selectedSource === key ? 'true' : undefined" tabindex="-1">
            {{ sourceLabel(data, key) }}
            <code v-if="source.commit" :title="source.commit">Commit {{ source.commit.slice(0, 12) }}</code>
            <code v-else-if="source.digest">Artifact SHA-256 {{ source.digest }}</code>
            <span v-else-if="source.local && data.snapshot" class="sub"> · Report snapshot {{ data.snapshot }}</span>
            <span v-if="source.error" class="sub"> · {{ source.error }}</span>
            <PublicationTrace v-else-if="!selectedSource && !source.local" :trace="publicationTrace(data,key)" compact />
          </li></ul>
        </details>
        <div v-if="pending" class="modes pending-modes" aria-hidden="true"></div>
        <div id="report-body" ref="content" tabindex="-1" :role="active ? 'tabpanel' : undefined" :aria-labelledby="active ? 'tab-' + active : undefined">
          <FederalStandards v-if="!pending && (route.mode === 'overview' || route.mode === 'scorecards')" :data="data" />
          <div v-if="listRole === 'meta' && route.mode === 'scorecards'" class="report-role-intro sk-meta-banner" data-role="meta">
            <p><strong>Meta-standards rate the standards themselves</strong>: whether each rule, scorecard, kind and field is tested, explained and decided. Portal operators work here. Gold means a standard is well-formed, not that the work passed. <a :href="hrefTo('scorecards')">{{ "The " + plural(roleCounts(located).standard, "standard") + " that rate the work →" }}</a></p>
          </div>
          <div v-else-if="listRole && route.mode === 'scorecards'" class="report-role-intro" data-role="standard">
            <p><strong>Standards rate the work</strong> your teams own: crates, pages, skills, workflows. Owners work here. <a :href="hrefTo('scorecards?role=meta')">{{ "The " + plural(roleCounts(located).meta, "meta-standard") + " that rate these standards →" }}</a></p>
          </div>
          <LifecyclePlanView v-if="data.lifecycle && (route.mode === 'overview' || route.mode === 'assessments')" :plan="data.lifecycle" />
          <slot v-if="home" name="home" :data="data" :summary="summary" />
          <ReportJourneys v-if="!pending && !homeOnly && !(workspace && actionsMode) && !data.publicCatalog && !extra && ((route.mode === 'overview' &&
            ['', 'brief', 'guide', 'standards'].includes(route.query?.view ?? '')) || (actionsMode && !requestAction))"
            :data="data" :query="route.query ?? {}" :live="Boolean(requestAction)" :actions="actionsMode" />
          <slot v-if="extra" name="extra-view" :route="route" :data="data" :scope="scope" />
          <div v-else-if="pending" class="view"><slot name="pending" :hash="hash" /></div>
          <ActionRunView v-else-if="actionsMode && requestAction && (route.query?.view === 'runs' || route.query?.run)"
            :request="requestAction" :run-id="route.query?.run" :entity="route.query?.entity" :execution-entity="route.query?.run_target" :viewer="data.viewer" />
          <ReportActions v-else-if="actionsMode" :id="route.id" :data="data" :entity="route.query?.entity" :request="requestAction" @select="selectAction">
            <template #default="{ id }">
              <MetaCatalogDetails :id="id" :data="data" :summary="summary" show-scores>
                <template v-if="$slots['entity-tools']" #entity-tools="context">
                  <slot :id="context.id" name="entity-tools" :source="context.source" :snapshot="context.snapshot" />
                </template>
              </MetaCatalogDetails>
            </template>
          </ReportActions>
          <div v-else-if="assessmentMode" class="view">
            <AssessmentView :id="route.id" :data="data" :mode="assessmentMode" :filters="route.query" :role="route.query?.role" />
            <MetaCatalogDetails v-if="route.catalogId" :id="route.catalogId" :data="data" :summary="summary">
              <template v-if="$slots['entity-tools']" #entity-tools="context">
                <slot :id="context.id" name="entity-tools" :source="context.source" :snapshot="context.snapshot" />
              </template>
            </MetaCatalogDetails>
          </div>
          <template v-else-if="!homeOnly">
            <ReportView :data="data" :summary="summary" :route="route" :filter-catalog="catalogFilter" @ready="ready">
              <template v-if="$slots['entity-tools']" #entity-tools="context">
                <slot :id="context.id" name="entity-tools" :source="context.source" :snapshot="context.snapshot" />
              </template>
            </ReportView>
            <slot v-if="route.mode === 'overview'" name="overview" :data="data" :summary="summary" />
          </template>
        </div>
      </component>
    </AppShell>
    <SideSheet v-if="!embedded && !data.publicCatalog" v-model:open="sharing" :title="destination ? 'Share finding' : 'Share this view'" size="narrow"
      description="The recipient needs access to the same report. Check for sensitive search terms before sharing.">
      <SavedViews v-if="sharing" :storage="savedKey" :destination="destination" />
    </SideSheet>
    <SideSheet v-model:open="exploring" :title="exploreLabel" description="Filter, group and compare every entity in scope. Choosing an entity opens its page.">
      <FederationExplorer ref="explorer" :data="federation" :scoped="scoped" :route="route" :storage-key="storageKey" />
    </SideSheet>
    <SideSheet v-model:open="scopeSheet" title="Scope" description="Choose which part of the federation the report lists." side="start" size="narrow">
      <ScopeTree v-model="scopeModel" :nodes="scopeNodes" label="Scope" :show-label="false" />
    </SideSheet>
    <div ref="tooltip" class="ftip" :hidden="!tip" aria-hidden="true" :style="tipPosition" @mouseenter="keepTip">{{ tip }}</div>
  </div>
</template>
