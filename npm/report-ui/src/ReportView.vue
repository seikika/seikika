<script setup lang="ts">
/**
 * Decide which results deserve investigation and what the snapshot covers.
 * @pageId overview
 * @entry
 * @audience newcomer
 * @task understand-health
 * @alternative overview.guide - The guide follows a specific question into the code.
 */
/**
 * Inspect detailed standings and supporting sections in one continuous report.
 * @pageId overview.full
 * @audience operator
 * @task inspect-complete-report
 * @alternative overview - The compact summary prioritizes the first decision.
 */
import { provide } from "vue";
import { definitionOf } from "./entity-page/definition";
import { modelSections, selectedPanel, standardFilters } from "./lib/standard-panel";
import type { Query } from "./lib/routes";
import StandardViews from "./views/StandardViews.vue";
import FederationSummary from "./views/FederationSummary.vue";
import CheckHistory from "./views/CheckHistory.vue";
import RelationshipPaths from "./views/RelationshipPaths.vue";
import ReaderEvidence from "./views/ReaderEvidence.vue";
import StandardsGuide from "./views/StandardsGuide.vue";
import SoftwareGuide from "./views/SoftwareGuide.vue";
import Briefing from "./views/ReportBriefing.vue";
import OutcomeMap from "./views/OutcomeMap.vue";
import { briefing } from "./lib/briefing";
import VerificationSummary from "./views/VerificationSummary.vue";
import VerificationDecision from "./views/VerificationDecision.vue";
import { decisionFor } from "./lib/verification";
import { hrefTo, currentRoute, go } from "./lib/nav";
import { computed, ref, shallowRef, watch, watchPostEffect } from "vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { entitySourceKeys, sourceLabel } from "./lib/federation";
import EntityPage from "@seikika/ui/components/EntityPage.vue";
import ScorecardPage from "@seikika/ui/components/ScorecardPage.vue";
import { entityOverview, lifecycleTone, reviewTitle } from "@seikika/ui/entity";
import { withViewFacts } from "./lib/view";
import EntityBody from "./entity-page/EntityBody.vue";
import ItemChecks from "./views/ItemChecks.vue";
import EntityConnections from "./EntityConnections.vue";
import { entityMapHref } from "./lib/entity-connections";
import type { BlockContext } from "./entity-page/types";
import { peekCatalogRegistry } from "./extensions/context";
import type { CatalogFilter, CatalogReport } from "./types";
import { kindRated, kindTitle } from "./lib/kinds";
import { fmt, plural } from "./lib/words";
import { shortId, title } from "./lib/rings";
import { catalogEntityPath, type Route } from "./lib/routes";
import { summarize, type Summary } from "./lib/summary";
import GroupStandings from "./GroupStandings.vue";
import OverviewLead from "./views/OverviewLead.vue";
import HomeInventory from "./views/HomeInventory.vue";
import OverviewStatusLine from "./views/OverviewStatusLine.vue";
import OverviewRest from "./views/OverviewRest.vue";
import { missingTarget } from "./lib/routes";
import CatalogLayout from "./extensions/CatalogLayout.vue";
import ExtensionOutlet from "./extensions/ExtensionOutlet.vue";
import { extensionEntity } from "./entity-page/extension-entity";
import NotFound from "./components/NotFound.vue";
import CatalogEntityFacts from "./CatalogEntityFacts.vue";
import ServiceRuntime from "./ServiceRuntime.vue";
import CatalogEntityContext from "./CatalogEntityContext.vue";
import MetaCatalogDetails from "./MetaCatalogDetails.vue";
import { VIEW_COMPONENTS } from "./views";
import EntityCrumbs from "./views/EntityCrumbs.vue";
import EntityFacts from "./views/EntityFacts.vue";
import EntityLanguages from "./views/EntityLanguages.vue";
import EntityLevelChips from "./views/EntityLevelChips.vue";
import KindRoster from "./views/KindRoster.vue";
import { finish } from "./lib/portfolio";
import { campaignRole, entitySide, hasBothRoles, sideReport } from "./lib/roles";
import { scorecardRole } from "@seikika/ui/standard-role";
import EntityScores from "./views/EntityScores.vue";
import ScorecardBody from "./views/ScorecardBody.vue";
import ScorecardIntro from "./views/ScorecardIntro.vue";
import ScorecardSidebar from "./views/ScorecardSidebar.vue";
import { basisCounts } from "./lib/basis";
import { hasStandards, useWorkspace } from "./lib/workspace";
import { entityNamer } from "./lib/entity-relations";
import { factText, factValue, fieldValue, kindDisplay, numericField } from "./lib/kind-display";

const workspace = useWorkspace();
const props = defineProps<{ data: CatalogReport; summary: Summary; route: Route; filterCatalog?: CatalogFilter }>();
// The overview's verdict and numbers are about the work: with meta-standards in the portal, they
// count only the standards' scorecards and the work's entities.
const work = computed(() => hasBothRoles(props.data)
  ? (() => {
    const side = sideReport(props.data, "standard");
    side.campaigns = Object.fromEntries(Object.entries(props.data.campaigns ?? {})
      .filter(([id]) => campaignRole(props.data, id) !== "meta"));
    return { data: side, summary: summarize(side) };
  })()
  : { data: props.data, summary: props.summary });
// Keep large directories bounded on first paint. The full report and every
// source-qualified route stay available, including for a single-source scope.
const compareFirst = computed(() => {
  const data = props.data;
  return !props.route.query?.view && Object.keys(data.scorecards).length >= 50 &&
    Object.values(data.sources ?? {}).filter(s => !s.repository && !s.local).length >= 5 &&
    !props.route.query?.scope && Object.values(data.scorecards).some(c => c.role !== "meta" && !c.compare);
});
const printInventory = ref(false);
const full = computed(() => props.route.query?.view === "full" || props.route.query?.view === "classic");
const brief = computed(() => briefing(work.value.summary.rows));
const meta = computed(() => briefing(props.summary.rows.filter(r => scorecardRole(r.sc) === "meta")));
const compact = computed(() => !!brief.value.sum.total && !props.data.publicCatalog && !full.value && !printInventory.value);
const emit = defineEmits<{ ready: [] }>();

const entity = computed(() => {
  const id = props.route.id;
  if (props.route.mode !== "entity" || !id || !props.summary.kindOf[id]) return null;
  const fields = {
    ...props.data.entities?.[id]?.fields, ...props.data.entityOverview?.[id],
  };
  const overview = withViewFacts(entityOverview(id, props.summary.kindOf[id], fields), props.data.views?.[id]);
  if (props.data.entityObservations?.[id]?.length) {
    overview.links = overview.links.map(link => ({ ...link, label: link.label !== "Source" ? link.label
      : link.href === fields.repositoryUrl ? "Repository" : link.href === fields.sourceUrl ? "Scanned revision" : link.label }));
  }
  return overview.title === id ? { ...overview, title: reviewTitle(id, fields, subject => entityNamer(props.data)(subject) ?? shortId(subject)) ?? shortId(id) } : overview;
});
const decision = computed(() => entity.value && decisionFor(props.data, entity.value.id));
const mapId = computed(() => props.route.query?.view === "map" ? entity.value?.id : undefined);
const previousMap = ref<string>();
watch(mapId, (current, previous) => { previousMap.value = current ? previous : undefined; });
const cardName = computed(() => {
  const name = props.route.name;
  return props.route.mode === "scorecard" && name && props.data.scorecards[name] ? name : null;
});

const catalogKind = computed(() => props.route.mode === "catalog" && props.route.kind && props.filterCatalog
  && props.route.query?.view !== "map" && Object.hasOwn(props.data.catalog, props.route.kind) ? props.route.kind : undefined);
const expression = computed(() => catalogKind.value ? props.route.query?.filter ?? "" : "");
const draft = ref("");
const catalogIds = shallowRef<ReadonlySet<string>>();
const filtering = ref(false);
const filterError = ref("");
watch([catalogKind, expression], ([, filter]) => { draft.value = filter; }, { immediate: true });
watch([catalogKind, expression, () => props.data.snapshot], async ([kind, filter, snapshot], _, onCleanup) => {
  const controller = new AbortController();
  onCleanup(() => controller.abort());
  catalogIds.value = undefined;
  filterError.value = "";
  filtering.value = Boolean(kind && filter);
  if (!kind || !filter || !props.filterCatalog) return;
  try {
    const ids = await props.filterCatalog(kind, filter, snapshot, controller.signal);
    if (!controller.signal.aborted) catalogIds.value = ids;
  } catch (error) {
    if (!controller.signal.aborted) filterError.value = (error as Error).message;
  } finally {
    if (!controller.signal.aborted) filtering.value = false;
  }
}, { immediate: true });
function submitFilter(filter: string) {
  const [path, query] = currentRoute().slice(1).split("?", 2);
  const params = new URLSearchParams(query);
  if (filter.trim()) params.set("filter", filter.trim());
  else params.delete("filter");
  go(path + (params.size ? "?" + params : ""));
}

// A new route draws the scorecard page afresh: its list scroll, filters and open rows start over.
const scorecardKey = computed(() => JSON.stringify([cardName.value, props.route.query ?? {}]));
// A scorecard whose every rule is tool-checked marks its page, so the basis key can step back.
const detailClass = computed(() => {
  const counts = basisCounts(cardName.value ? props.data.scorecards[cardName.value].rules : undefined);
  return counts.judged || !counts.measured ? "" : "allmeasured";
});
// A link to something this snapshot lacks, or that the report cannot read, gets a page saying so.
const missing = computed(() => missingTarget(props.data, props.route));
const page = computed(() => missing.value ? undefined : VIEW_COMPONENTS[props.route.mode]);
const notFound = computed(() => missing.value ?? (page.value ? null : "This link could not be read."));
// The overview draws the group standings between its lead and the rest.
const overview = computed(() => props.route.mode === "overview" && !missing.value);

// The app moves focus once the page for a route has rendered.
watchPostEffect(() => {
  void [props.route, props.data, catalogIds.value];
  if (!filtering.value && !filterError.value) emit("ready");
});

const displayId = computed(() => entity.value && (props.data.entitySources?.[entity.value.id]?.original ?? entity.value.id));
const sources = computed(() => entity.value ? entitySourceKeys(props.data, entity.value.id) : []);
const facts = ref<HTMLElement>();
function showSourceFields() {
  if (facts.value instanceof HTMLDetailsElement) facts.value.open = true;
  // The first field card's own heading ("Inventory fields"), else the section's question.
  const heading = facts.value?.querySelector<HTMLElement>('[data-section="fields"] .entity-question-blocks :is(h2, h3, h4)')
    ?? facts.value?.querySelector<HTMLElement>('[data-section="fields"] h3')
    ?? facts.value?.querySelector<HTMLElement>("h2, h3");
  if (!heading) return;
  heading.tabIndex = -1;
  heading.focus({ preventScroll: true });
  heading.scrollIntoView({ block: "start" });
}
/**
 * A scorecard's entity page shows the scorecard's view in its own section, well below the fold on
 * a phone, so the header offers the jump to its entity filters: how many it scores, and a way there.
 */
const scorecardScored = computed(() => {
  const detail = entity.value ? props.data.metaDetails?.[entity.value.id] : undefined;
  if (!pageSpec.value || detail?.kind !== "Scorecard") return undefined;
  return Object.values(props.data.scores[detail.name] ?? {}).filter(row => row.level !== "skipped").length;
});
function showScorecardEntities() {
  const heading = facts.value?.querySelector<HTMLElement>('[data-jump="entities"]');
  if (!heading) return;
  const behavior = matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth";
  heading.scrollIntoView({ block: "start", behavior });
  heading.focus({ preventScroll: true });
}
const offer = computed(() => entity.value && props.data.actions?.some(item => item.entities.includes(entity.value!.id)));
const service = computed(() => {
  const item = entity.value;
  if (item?.kind !== "Service") return;
  const detail = props.data.entities?.[item.id];
  if (typeof detail?.fields.code === "string") return detail;
});
// The core's page spec lays out the body, unless a v1 layout extension arranges this kind's regions,
// or the report predates page specs.
// The app requests the extension module on entity routes; reading it must not load it elsewhere.
const registry = peekCatalogRegistry();
const pageSpec = computed(() => entity.value && !registry?.value.layout(entity.value.kind)
  ? props.data.kinds?.[entity.value.kind]?.page ?? props.data.pageTemplates?.guide : undefined);
// A version 2 page extension arranges the page's sections; the host still draws each one.
const pageExtension = computed(() => entity.value && pageSpec.value ? registry?.value.page(entity.value.kind) : undefined);
const standardId = computed(() => {
  if (props.data.publicCatalog || pageExtension.value) return undefined;
  if (entity.value) return pageSpec.value?.template === "model" ? entity.value.id : undefined;
  return cardName.value || props.route.mode === "rule" ? props.route.catalogId : undefined;
});
const definition = computed(() => standardId.value && definitionOf({data:props.data,id:standardId.value}));
const panel = computed(() => definition.value ? selectedPanel(props.route.query) : "results");
// In a workspace the kind's facts sit under the title, where a reader decides whether this is the right page.
// Numbers keep their own block, which compares them with the kind's other entities.
const headerFacts = computed(() => {
  const item = entity.value;
  if (!item || !workspace()) return [];
  const facts = kindDisplay(props.data, item.kind).facts;
  if (!props.data.kinds?.[item.kind]?.display?.facts?.length || facts.some(numericField)) return [];
  const fields = props.data.entities?.[item.id]?.fields;
  return facts.filter(fact => fact.field !== "owner" && fact.field !== "ownership").flatMap(fact => {
    const value = fieldValue(fields, fact.field);
    const shown = factValue(fact, value);
    if (shown === undefined || shown === "") return [];
    const peer = typeof value === "string" && props.summary.kindOf[value] ? hrefTo(catalogEntityPath(props.data, value)) : undefined;
    const text = (peer && entityNamer(props.data)(String(value))) || factText(fact, value, entityNamer(props.data));
    return [{ label: fact.label, text, tone: fact.field === "lifecycle" ? lifecycleTone(value) : undefined, href: peer ?? (MAILBOX.test(text) ? "mailto:" + text : undefined) }];
  });
});
const MAILBOX = /^[\w.+-]+@[\w-]+(?:\.[\w-]+)+$/;
const ownerLabel = computed(() => entity.value?.owner ? entityNamer(props.data)(entity.value.owner) : undefined);
const rubricQuestions = computed(() => {
  const item = entity.value;
  if (item?.kind !== "Rubric") return undefined;
  const detail = props.data.metaDetails?.[item.id];
  return (props.data.rubrics?.[item.id] ??
    (detail?.kind === "Rubric" ? props.data.rubrics?.[detail.name] : undefined))?.criteria;
});
const visibleSpec = computed(() => {
  const full = pageSpec.value;
  // Everybody knows what a team and a person are, and the field list repeats the page, except a person's.
  const person = workspace() && ["Group", "User"].includes(entity.value?.kind ?? "");
  // A kind that names no facts to lead with has only its field list to show.
  const leads = Boolean(props.data.kinds?.[entity.value?.kind ?? ""]?.display?.facts?.length);
  const spec = full && workspace() ? { ...full, sections: full.sections.map(section => ({
    ...section, collapsed: section.collapsed || section.id === "fields" && leads && sources.value.length < 2 && entity.value?.kind !== "User",
    // Nothing answers the second half in a portal that rates nothing.
    question: Object.keys(props.data.scorecards).length ? section.question
      : section.question?.replace(", and how is it doing?", entity.value?.kind === "Group" ? ", and who is on it?" : "?"),
    blocks: section.blocks?.filter(block => !("facts" in block && headerFacts.value.length) && !("about" in block && person)),
  })) } : full;
  if (spec?.template === "model" && entity.value?.kind === "Rubric" && !pageExtension.value) {
    // Readers opening a rubric need its questions before its own quality scores.
    const own = spec.sections.find(section => section.id === "own");
    if (own) return { ...spec, sections: [own, ...spec.sections.filter(section => section !== own)] };
  }
  return spec && definition.value ? modelSections(spec,panel.value) : spec;
});
const compactCatalog = typeof matchMedia === "function" && matchMedia("(max-width: 600px)").matches;
const draftFilters = ref<Query>();
provide(standardFilters,draftFilters);
watch(() => props.route, () => { draftFilters.value = undefined; });
const pageSections = computed(() => pageSpec.value?.sections.map(section => section.id) ?? []);
const pageEntity = computed(() => entity.value ? extensionEntity(props.data, entity.value.id) : undefined);
const blockContext = computed<BlockContext | undefined>(() => entity.value ? {
  data: props.data, summary: props.summary, id: entity.value.id, kind: entity.value.kind,
  title: entity.value.title, query: props.route.query, service: service.value,
} : undefined);
// A campaign's score as a standards document is independent of progress toward its goal.
const goal = computed(() => {
  const detail = entity.value && props.data.metaDetails?.[entity.value.id];
  if (!pageSpec.value || detail?.kind !== "Campaign") return;
  const campaign = props.data.campaigns?.[detail.name];
  if (!campaign) return;
  const meta = hasBothRoles(props.data) && campaignRole(props.data, detail.name) === "meta";
  return { meta, plan: finish(campaign) };
});
const rosterRole = computed(() => entity.value ? entitySide(props.data, entity.value.id, entity.value.kind) : undefined);
const scoredBy = computed(() => {
  const id = entity.value?.id;
  return id ? Object.keys(props.data.scores).filter(name => props.data.scores[name][id]) : [];
});
</script>

<template>
  <EntityConnections v-if="mapId && entity" :id="mapId" :key="mapId" :filter="route.query?.q" :data="data" :summary="summary"
    :name="entity.title" :scope="route.query?.scope" :previous="previousMap" :origin="route.query?.entity" />
  <div v-else-if="entity" class="entity-shell" :class="{ 'has-roster': pageSpec && !goal }">
  <KindRoster v-if="pageSpec && !goal" :id="entity.id" :key="entity.kind" :data="data" :summary="summary" :kind="entity.kind" :role="rosterRole" />
  <EntityPage :entity="entity" heading="h2" class="view report-entity" :owner-label="ownerLabel"
    :owner-href="entity.owner && summary.kindOf[entity.owner] ? hrefTo(catalogEntityPath(data, entity.owner)) : undefined">
    <template v-if="headerFacts.length" #facts>
      <p v-for="fact in headerFacts" :key="fact.label"><strong>{{ fact.label }}</strong>{{ " " }}<a v-if="fact.href" :href="fact.href">{{ fact.text }}</a><span v-else-if="fact.tone" class="sk-badge" :data-tone="fact.tone">{{ fact.text }}</span><template v-else>{{ fact.text }}</template></p>
    </template>
    <template #header-actions><a class="sk-button" :href="entityMapHref(entity.id, route.query?.scope)">View connections</a></template>
    <template #breadcrumbs><EntityCrumbs :id="entity.id" :data="data" :summary="summary" /></template>
    <template #meta>
      <p v-if="rubricQuestions?.length"><strong>First of {{ rubricQuestions.length }} criteria</strong><br />{{ rubricQuestions[0].question }}</p>
      <div v-if="goal" class="campaign-progress">
        <a :href="hrefTo(goal.meta ? 'campaigns?role=meta' : 'campaigns')">{{ goal.meta ? "Meta-standard campaigns" : "Campaigns" }}</a>
        <strong v-if="goal.plan"> · {{ goal.plan.met }} of {{ goal.plan.total }} meet the goal · target {{ goal.plan.target }}% · {{ goal.plan.needed ? fmt(goal.plan.needed) + " more needed" : "On target" }}</strong>
        <span v-else> · No measured progress</span>
      </div>
      <code v-if="!decision && !workspace() && displayId !== entity.title">{{ displayId }}</code>
      <div v-for="source in sources" :key="source" class="sub">{{ sourceLabel(data, source) }}</div>
      <button v-if="sources.length > 1" type="button" class="link source-fields-jump" @click="showSourceFields">View source fields</button>
      <button v-if="scorecardScored !== undefined && panel === 'results'" type="button" class="link scorecard-entities-jump" @click="showScorecardEntities">{{ "Filter entities (" + fmt(scorecardScored) + ") ↓" }}</button>
      <div class="sub">{{ kindTitle(data, entity.kind) }}
        <template v-if="!definition && !data.publicCatalog && (scoredBy.length || kindRated(data, entity.kind)) && (!workspace() || hasStandards(data))"> · {{ plural(scoredBy.length, "scorecard") }}</template>
        <template v-if="workspace() && displayId !== entity.title"> · <code>{{ displayId }}</code></template>
        <span v-else-if="data.snapshot != null" class="asof"> · as of snapshot <code>{{ data.snapshot }}</code></span>
      </div>
      <ItemChecks v-if="scoredBy.length && !decision && !definition && !rubricQuestions" :id="entity.id" :data="data" :scope="route.query?.scope" />
      <EntityLanguages :id="entity.id" :data="data" :kind="entity.kind" />
      <VerificationDecision v-if="decision" :result="decision" detail />
      <span v-if="goal && !data.publicCatalog && scoredBy.length">Campaign quality</span>
      <EntityLevelChips v-if="!decision && !data.publicCatalog && !definition && !rubricQuestions" :id="entity.id" :data="data" :summary="summary" :no-totals="Boolean(pageSpec)" />
    </template>
    <StandardViews v-if="definition" :id="standardId" :data="data" :def="definition" :query="route.query" model />
    <component :is="decision ? 'details' : 'div'" v-if="pageSpec && blockContext" :key="entity.id" ref="facts" class="entity-body" :class="{ 'projection-details': decision }">
      <template v-if="decision">
        <summary>Scorecard, connections and source fields</summary>
        <code>{{ entity.id }}</code>
      </template>
      <template v-if="pageExtension">
        <slot :id="entity.id" name="entity-tools" :source="data.entitySources?.[entity.id]?.source" :snapshot="data.snapshot" />
        <ExtensionOutlet :key="entity.id" :extension="pageExtension" :entity-id="entity.id" :kind="entity.kind" :entity="pageEntity" :sections="pageSections">
          <EntityBody :spec="pageSpec" :ctx="blockContext" slotted />
        </ExtensionOutlet>
      </template>
      <EntityBody v-else-if="visibleSpec" :key="entity.id" :spec="visibleSpec" :ctx="blockContext">
        <template #before><slot :id="entity.id" name="entity-tools" :source="data.entitySources?.[entity.id]?.source" :snapshot="data.snapshot" /></template>
      </EntityBody>
    </component>
    <section v-if="rubricQuestions && scoredBy.length" aria-label="Rubric quality">
      <h3>Rubric quality</h3>
      <ItemChecks :id="entity.id" :data="data" :scope="route.query?.scope" />
      <EntityLevelChips v-if="!data.publicCatalog" :id="entity.id" :data="data" :summary="summary" :no-totals="Boolean(pageSpec)" />
    </section>
    <EntityFacts v-if="!pageSpec" :id="entity.id" :data="data" :kind="entity.kind" />
    <CatalogLayout v-if="!pageSpec" :entity-id="entity.id" :kind="entity.kind">
      <template #context>
        <slot :id="entity.id" name="entity-tools" :source="data.entitySources?.[entity.id]?.source" :snapshot="data.snapshot" />
        <CatalogEntityContext :id="entity.id" :data="data" />
      </template>
      <template #scores><section v-if="!data.publicCatalog" :key="entity.id"><EntityScores :id="entity.id" :data="data" :summary="summary" /></section></template>
      <template #facts>
        <div ref="facts">
          <ServiceRuntime v-if="service" :id="entity.id" :data="data" :detail="service" />
          <CatalogEntityFacts v-else :id="entity.id" :data="data" :summary="summary" />
        </div>
      </template>
      <template #actions>
        <SectionCard v-if="offer" title="Actions">
          <a :href="hrefTo('actions?entity=' + encodeURIComponent(entity.id))">Preview actions for {{ entity.title }}</a>
        </SectionCard>
      </template>
    </CatalogLayout>
  </EntityPage>
  </div>
  <div v-else-if="cardName" class="view split">
    <section><ScorecardSidebar :key="scorecardKey" :data="data" :summary="summary" :active="cardName" /></section>
    <section :class="detailClass">
      <div><ScorecardIntro :key="scorecardKey" :data="data" :summary="summary" :active="cardName" /></div>
      <ScorecardPage :title="title(data, cardName)" heading="h2">
        <template #header-actions><code class="sub">{{ cardName }}</code></template>
        <StandardViews v-if="definition" :id="standardId" :data="data" :def="definition" :query="route.query" />
        <div v-if="panel === 'results'"><ScorecardBody :key="scorecardKey" :data="data" :summary="summary" :route="route" :active="cardName" :catalog-id="route.catalogId" /></div>
      </ScorecardPage>
      <MetaCatalogDetails v-if="route.catalogId && panel === 'results'" :id="route.catalogId" :data="data" :summary="summary" :scope="route.query?.scope" show-scores>
        <template v-if="$slots['entity-tools']" #entity-tools="context">
          <slot name="entity-tools" v-bind="context" />
        </template>
      </MetaCatalogDetails>
    </section>
  </div>
  <div v-else-if="catalogKind" class="view">
    <component :is="workspace() || compactCatalog ? 'details' : 'div'" class="report-advanced" :open="expression ? true : undefined">
    <summary v-if="workspace() || compactCatalog">Filter with an expression</summary>
    <form class="report-filters report-catalog-filter" @submit.prevent="submitFilter(draft)">
      <label>
        <span>CEL filter over <code>entity</code></span>
        <input v-model="draft" placeholder="entity.ownership.status != 'verified'" />
      </label>
      <button type="submit">Apply</button>
      <button v-if="expression" type="button" @click="submitFilter('')">Clear CEL filter</button>
    </form>
    </component>
    <p v-if="filtering" role="status">Applying filter…</p>
    <p v-else-if="filterError" role="alert">{{ filterError }}</p>
    <component :is="page" v-else-if="page" :data="data" :summary="summary" :route="route" :catalog-ids="catalogIds" />
    <NotFound v-else :message="notFound ?? ''" />
  </div>
  <div v-else-if="route.catalogId" class="view">
    <template v-if="definition && definition.kind === 'rule'">
      <h2 v-if="panel !== 'results'">{{ definition.card.rules[definition.rule].title || definition.rule }}</h2>
      <StandardViews :id="standardId" :data="data" :def="definition" :query="route.query" />
    </template>
    <template v-if="panel === 'results'">
      <component :is="page" v-if="page" :data="data" :summary="summary" :route="route" />
      <NotFound v-else :message="notFound ?? ''" />
    </template>
    <MetaCatalogDetails v-if="panel === 'results'" :id="route.catalogId" :data="data" :summary="summary" :scope="route.query?.scope" show-scores>
      <template v-if="$slots['entity-tools']" #entity-tools="context">
        <slot name="entity-tools" v-bind="context" />
      </template>
    </MetaCatalogDetails>
  </div>
  <div v-else-if="overview && !data.publicCatalog && route.query?.view === 'standards'" class="view">
    <StandardsGuide :data="data" :query="route.query" />
  </div>
  <div v-else-if="overview && !data.publicCatalog && route.query?.view === 'guide'" class="view">
    <SoftwareGuide :data="data" :query="route.query" />
  </div>
  <div v-else-if="overview && !data.publicCatalog && route.query?.view === 'outcomes'" class="view">
    <OutcomeMap v-if="route.query.role === 'meta'" :data="data" :brief="meta" :query="route.query" />
    <OutcomeMap v-else :data="work.data" :brief="brief" :query="route.query" />
  </div>
  <div v-else-if="overview && !data.publicCatalog && !data.sources && !data.viewer && route.query?.view === 'history'" class="view">
    <CheckHistory :key="data.portal" :data="data" />
  </div>
  <div v-else-if="overview && !data.publicCatalog && !data.sources && route.query?.view === 'network'" class="view">
    <RelationshipPaths :key="route.query?.edge" :data="data" :selection="route.query?.edge" :filter="route.query?.q" />
  </div>
  <div v-else-if="overview && data.readerEvidence && route.query?.view === 'study'" class="view">
    <ReaderEvidence :study="data.readerEvidence" />
  </div>
  <FederationSummary v-else-if="overview && !data.publicCatalog && data.publishedCards &&
    (route.query?.view === 'practices' || route.query?.view === 'sources' || route.query?.source || (!route.query?.view && route.query?.card) || compareFirst)"
    :data="data" :query="route.query" :route="route.query?.source || route.query?.view === 'sources' ? route : undefined" />
  <div v-else-if="overview" class="view report-overview">
    <a v-if="data.publishedCards && !data.publicCatalog" :href="hrefTo('overview?view=practices' + (route.query?.scope ? '&scope=' + encodeURIComponent(route.query.scope) : ''))">Compare published checks</a>
    <VerificationSummary :data="data" />
    <Briefing v-if="!data.publicCatalog && brief.sum.total" v-model:inventory="printInventory" :brief="brief" :data="work.data"
      :scope="route.query?.scope" :repo="work.summary.repo" :full="full" :meta="hasBothRoles(data) ? meta.sum : undefined" />
    <OverviewLead v-if="!data.publicCatalog && !compact" :data-focus="full ? '' : undefined" :data="work.data" :summary="work.summary" />
    <HomeInventory :compact="compact" :data="data" :summary="summary" :route="route">
      <template v-if="!data.publicCatalog" #status><OverviewStatusLine v-if="!compact" :data="work.data" :summary="work.summary" /></template>
    </HomeInventory>
    <GroupStandings v-if="!compact" :data="data" :summary="summary" />
    <OverviewRest v-if="!compact" :data="data" :summary="summary" />
  </div>
  <div v-else-if="page" class="view"><component :is="page" :data="data" :summary="summary" :route="route" v-bind="route.mode === 'catalog' ? { catalogIds } : {}" /></div>
  <div v-else class="view"><NotFound :message="notFound ?? ''" /></div>
</template>

<style scoped>
.projection-details{min-width:0;overflow-wrap:anywhere}
.projection-details>summary{cursor:pointer;padding:12px 0}
.projection-details:not([open]){display:block}
.projection-details>code{white-space:normal}
</style>
