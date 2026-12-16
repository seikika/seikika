<script setup lang="ts">
/**
 * Locate a recorded assessment and check which work it evaluated.
 * @pageId assessments
 * @audience reviewer
 * @task find-assessment
 * @alternative rubrics - The rubric list describes criteria available for future reviews.
 */
/**
 * Examine a recorded judgment and the evidence that supports it.
 * @pageId assessment
 * @audience reviewer
 * @task inspect-assessment
 * @alternative rubric - The rubric describes how to judge a case.
 */
/**
 * Choose the evaluation criteria that apply to a subject.
 * @pageId rubrics
 * @audience reviewer
 * @task select-rubric
 * @alternative assessments - Assessment history contains previous judgments.
 */
/**
 * Read the questions and examples needed to judge a subject consistently.
 * @pageId rubric
 * @audience reviewer
 * @task interpret-criteria
 * @alternative assessment - A recorded review shows a single application of the criteria.
 */
import { hrefTo, replaceRoute } from "./lib/nav";
import { computed, ref, watch } from "vue";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import ValueProvenance from "@seikika/ui/components/ValueProvenance.vue";
import { scorecardRole } from "@seikika/ui/standard-role";
import PageHeader from "@seikika/ui/components/PageHeader.vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { useGridView } from "@seikika/ui/grid-view";
import AssessmentScores from "./AssessmentScores.vue";
import AssessmentSubject from "./views/AssessmentSubject.vue";
import { assessmentColumns, assessmentRowKey, assessmentRows } from "./lib/assessment-grid";
import { assessmentIndex, hasRunTime, reviewQualification, rubricTitle, runDate, uniqueLinks, verdictLabel, type AssessmentFilters } from "./lib/assessments";
import { writingCoverage, writingLabels } from "./lib/writing-review";
import { kindTitle } from "./lib/kind-title";
import type { CatalogReport, ReportData } from "./types";
import "./assessments.css";
import CollectionView from "@seikika/ui/components/CollectionView.vue";
import type { DataGridColumn } from "@seikika/ui/data-grid";
import { assessmentRole, hasBothRoles, kindsById, rubricRole, sideOf } from "./lib/roles";
import { useListLayout } from "./lib/list-layout";
import { matches } from "./lib/list-filter";
import { assessmentTrace } from "./lib/judgment-provenance";

const props = defineProps<{
  data: ReportData;
  mode: "assessments" | "assessment" | "rubrics" | "rubric";
  id?: string;
  filters?: AssessmentFilters;
  /** `meta` lists the meta-standards' rubrics and runs when the report has both roles. */
  role?: string;
}>();

const index = computed(() => assessmentIndex(props.data));
const rubrics = computed(() => index.value.rubrics);
const runs = computed(() => index.value.runs);
const run = computed(() => runs.value.find(item => item.id === props.id));
const review = computed(() => runs.value.find(item => item.id === run.value?.reviewId));
const unavailableReview = "Review status unavailable";
const reviewState = computed(() => {
  if (run.value?.isReview && run.value.rubricName === "assessment-quality") return "Reviews stop here";
  if (run.value?.reviewState === "stale" || run.value?.sameAssessor) return "No current independent review";
  if (run.value?.reviewVerdict) return "Current independent review";
  if (review.value) return "Independence unverified";
  return run.value?.reviewState === "missing" ? "No review recorded" : unavailableReview;
});
const rubric = computed(() => rubrics.value.find(item => item.id === (props.mode === "assessment" ? run.value?.rubricId : props.id)));
// Rubrics and runs about the portal's own standards are the meta-standards'; the rest are the work's.
const split = computed(() => hasBothRoles(props.data));
const kindOfId = computed(() => kindsById(props.data));
const runSide = (item: { rubricId?: string; subjectId?: string }) => sideOf(assessmentRole(props.data, item, kindOfId.value));
const rubricSide = (item: { definition: { kind?: string } }) => sideOf(rubricRole(item.definition, props.data.kinds));
const side = computed(() => {
  if (!split.value) return undefined;
  if (props.mode === "assessment") return run.value ? runSide(run.value) : "standard";
  if (props.mode === "rubric") return rubric.value ? rubricSide(rubric.value) : "standard";
  return props.role === "meta" ? "meta" : "standard";
});
const sideRuns = computed(() => side.value ? runs.value.filter(item => runSide(item) === side.value) : runs.value);
const sideRubrics = computed(() => side.value ? rubrics.value.filter(item => rubricSide(item) === side.value) : rubrics.value);
const sideQuery = computed(() => side.value === "meta" ? "?role=meta" : "");
const listTitle = (words: string) => side.value === "meta" ? "Meta-standard " + words.toLowerCase() : words;
const encode = encodeURIComponent;
function view(mode: "assessments" | "assessment" | "rubrics" | "rubric", id?: string) {
  return hrefTo(mode + (id ? "/" + encode(id) : mode === "assessments" || mode === "rubrics" ? sideQuery.value : ""));
}
const cardHref = (id: string) => hrefTo("scorecard/" + encode(id));
const ruleHref = (card: string, rule: string) => hrefTo("rule/" + encode(card) + "/" + encode(rule));
const filteredHref = (id: string) => hrefTo("assessments?" + new URLSearchParams({ ...(side.value === "meta" ? { role: "meta" } : {}), rubric: id }));

const selected = ref("");
const selectedVerdict = ref("");
const query = ref("");
const verdictFilter = ["pass", "fail", "unsure"] as const;
const layoutKey = computed(() => "seikika.grid.assessments:" + location.pathname + ":" + props.data.portal + ":" + (props.data.viewer ?? ""));
const { grouping, columnOrder, columnVisibility, pinned, reset: resetColumns } = useGridView(() => layoutKey.value, () => ({
  grouping: [], columnOrder: [], columnVisibility: {}, pinned: ["subject"],
}));
watch(() => [props.mode, props.filters], () => {
  selected.value = props.filters?.rubric ?? "";
  selectedVerdict.value = verdictFilter.find(item => item === props.filters?.verdict) ?? "";
  query.value = props.filters?.q ?? "";
}, { immediate: true });
watch([selected, selectedVerdict, query], () => {
  if (props.mode !== "assessments") return;
  const params = new URLSearchParams();
  for (const [key, value] of [["rubric", selected.value], ["verdict", selectedVerdict.value], ["q", query.value]]) {
    if (value) params.set(key, value);
    else params.delete(key);
  }
  if (side.value === "meta") params.set("role", "meta");
  replaceRoute("assessments" + (params.size ? "?" + params : ""));
});
const filtered = computed(() => {
  const term = query.value.trim().toLowerCase();
  return sideRuns.value.filter(item =>
    (!selected.value || item.rubricId === selected.value) &&
    (!selectedVerdict.value || item.verdict === selectedVerdict.value) &&
    (!term || [item.subjectTitle, item.subject, item.rubricName, item.assessor, item.source]
      .some(value => value?.toLowerCase().includes(term))));
});
function clear() {
  selected.value = selectedVerdict.value = query.value = "";
}
const gridRows = computed(() => assessmentRows(filtered.value, id => view("assessment", id)));
const gridColumns = computed(() => assessmentColumns(gridRows.value));
const failingSummary = computed(() => {
  const rows = gridRows.value;
  const failing = rows.filter(row => row.resultStatus === "fail");
  const passing = rows.filter(row => row.resultStatus === "pass").length;
  const parts: string[] = [];
  if (failing.length) {
    const first = failing[0];
    const rest = failing.slice(1);
    const assessors = [...new Set(rest.map(row => row.assessor).filter(Boolean))];
    const more = !rest.length ? ""
      : assessors.length === 1 ? ", and " + rest.length + " more assessed by " + assessors[0]
        : ", and " + rest.length + " more";
    parts.push((failing.length === 1 ? "Failing run: " : failing.length + " failing runs: ")
      + first.subject + (first.assessor ? ", assessed by " + first.assessor : "") + more);
  }
  if (passing) parts.push(passing + (passing === 1 ? " current pass" : " current passes"));
  return parts.join(". ") + (parts.length ? "." : "");
});
const latestSummary = computed(() => {
  const row = gridRows.value[0];
  if (!row) return "";
  const when = row.when && row.when !== "Date unavailable" ? ", recorded " + row.when : "";
  return "Latest: " + row.subject + " on " + row.rubric + " is " + row.result + when + ".";
});
const order = { fail: 0, unsure: 1, pass: 2, unknown: 3 };
const results = computed(() => [...(run.value?.criteria ?? [])].sort((a, b) => order[a.verdict] - order[b.verdict]));
const passed = computed(() => results.value.filter(result => result.verdict === "pass").length);
const rubricChanged = computed(() => {
  const recorded = run.value?.rubricHash;
  const current = rubric.value?.definition.rubricHash;
  return Boolean(recorded && current && recorded !== current);
});
const questions = computed(() => new Map(rubricChanged.value ? [] : rubric.value?.definition.criteria.map(criterion => [criterion.name, criterion.question])));
const coverage = computed(() => rubric.value && writingCoverage(props.data, rubric.value.id));
const links = computed(() => uniqueLinks(rubric.value?.definition.links ?? []));
const evidenceLinks = computed(() => uniqueLinks([
  ...results.value.flatMap(result =>
    [...result.reason.matchAll(/https?:\/\/[^\s`<>"']+/g)].map(([url]) => ({ url: url.replace(/[.,);\]]+$/, "") }))),
]));
const paths = computed(() => [...new Set([run.value?.path, ...(run.value?.citations ?? [])].filter(Boolean))]);
const trace = computed(() => run.value && assessmentTrace(props.data, run.value, evidenceLinks.value, rubric.value?.definition));
const runTitle = computed(() => {
  const item = run.value;
  if (!item?.subjectTitle) return item?.isReview ? "Assessment review" : "Assessment";
  if (!item.isReview) return item.subjectTitle;
  return (item.reviewProvenance?.stale ? "Historical review of " : "Review of ") + item.subjectTitle;
});
const runRubric = computed(() => run.value?.rubricName ? rubricTitle(run.value.rubricName) : "Rubric unavailable");
const rubricLayout = useListLayout(() => ({ mode: props.mode, query: props.filters as Record<string, string> }), "rubrics", "cards", () => props.mode === "rubrics");
const rubricQuery = ref(props.filters?.q ?? "");
// The component is reused across modes and sides, so the search follows the address.
watch(() => props.mode + "\u0000" + (props.role ?? "") + "\u0000" + (props.filters?.q ?? ""), () => { rubricQuery.value = props.filters?.q ?? ""; });
const shownRubrics = computed(() => sideRubrics.value.filter(item =>
  matches(rubricQuery.value, rubricTitle(item.definition.name), item.definition.description, kindTitle(props.data, item.definition.kind), item.source)));
type RubricItem = (typeof rubrics.value)[number];
const RUBRIC_COLUMNS: DataGridColumn<RubricItem>[] = [
  { id: "rubric", header: "Rubric", value: item => rubricTitle(item.definition.name), href: item => view("rubric", item.id), context: item => item.definition.description?.split(/(?<=\.)\s/)[0] || undefined, groupable: false, size: 320 },
  { id: "kind", header: "Judges", value: item => kindTitle(props.data, item.definition.kind), aggregate: "count", size: 180 },
  { id: "criteria", header: "Criteria", value: item => item.definition.criteria.length, groupable: false, size: 100 },
  { id: "runs", header: "Runs", value: item => item.runs.length, groupable: false, size: 90 },
  { id: "source", header: "Published by", value: item => item.source ?? "", size: 180, visible: false },
];
</script>

<template>
  <section class="assessment-view">
    <nav v-if="mode === 'assessment' || mode === 'rubric'" aria-label="Assessment breadcrumb" class="assessment-breadcrumb">
      <a :href="view('assessments')">{{ listTitle("Assessments") }}</a>
      <template v-if="mode === 'rubric'"><span aria-hidden="true">/</span><a :href="view('rubrics')">Rubrics</a></template>
    </nav>

    <template v-if="mode === 'assessments' || mode === 'rubrics'">
      <PageHeader :title="listTitle(mode === 'rubrics' ? 'Rubrics' : 'Assessments')" heading="h2" />
      <nav class="assessment-nav" aria-label="Assessment views">
        <a :href="view('assessments')" :aria-current="mode === 'assessments' ? 'page' : undefined">Recent runs <span>{{ sideRuns.length }}</span></a>
        <a :href="view('rubrics')" :aria-current="mode === 'rubrics' ? 'page' : undefined">Rubrics <span>{{ sideRubrics.length }}</span></a>
      </nav>
    </template>

    <template v-if="mode === 'assessments'">
      <SectionCard v-if="!sideRuns.length" title="No assessment runs yet" heading="h3">
        <p v-if="sideRubrics.length">Browse the rubrics to see what this portal is ready to assess.</p>
        <p v-else>This portal has no published assessment results or rubrics in this snapshot.</p>
        <a v-if="sideRubrics.length" :href="view('rubrics')">Browse rubrics</a>
      </SectionCard>
      <section v-else class="seikika-section" aria-label="Recent runs">
        <p v-if="failingSummary" class="assessment-tally">{{ failingSummary }}</p>
        <p v-if="latestSummary" class="assessment-muted">{{ latestSummary }}</p>
        <div class="assessment-filters">
          <label>Search runs <input v-model="query" type="search" placeholder="Subject, rubric or assessor"></label>
          <label v-if="sideRubrics.length">Rubric
            <select v-model="selected">
              <option value="">All rubrics</option>
              <option v-for="item in sideRubrics" :key="item.id" :value="item.id">{{ rubricTitle(item.definition.name) }}{{ item.source ? ' · ' + item.source : '' }}</option>
            </select>
          </label>
          <label>Result
            <select v-model="selectedVerdict">
              <option value="">All results</option>
              <option v-for="item in verdictFilter" :key="item" :value="item">{{ verdictLabel(item) }}</option>
            </select>
          </label>
          <button type="button" class="assessment-button" @click="resetColumns">Reset columns</button>
        </div>
        <div v-if="filtered.length" class="assessment-runs">
          <DataGrid :columns="gridColumns" :rows="gridRows" :row-key="assessmentRowKey"
            :caption="filtered.length.toLocaleString() + (filtered.length === 1 ? ' assessment run' : ' assessment runs')"
            leaf-noun="runs" :height="filtered.length > 30 ? 'min(70vh, 36rem)' : 'none'"
            v-model:grouping="grouping" v-model:column-order="columnOrder"
            v-model:column-visibility="columnVisibility" v-model:pinned="pinned" />
        </div>
        <p v-else>No runs match your filters. <button type="button" class="assessment-button" @click="clear">Clear filters</button></p>
      </section>
    </template>

    <template v-else-if="mode === 'rubrics'">
      <p v-if="!sideRubrics.length">This snapshot has no rubric definitions{{ side === "meta" ? " about the portal's own standards" : "" }}.</p>
      <CollectionView v-else v-model:layout="rubricLayout" v-model:query="rubricQuery" noun="rubrics" :shown="shownRubrics.length" :total="sideRubrics.length" search-label="Search rubrics">
        <template #cards>
          <div class="cards rubric-cards">
            <a v-for="item in shownRubrics" :key="item.id" :href="view('rubric', item.id)" :class="['card', 'rubric-card', { 'sk-meta-surface': side === 'meta' }]">
              <div>
                <div class="t">{{ rubricTitle(item.definition.name) }}</div>
                <div class="s">{{ kindTitle(data, item.definition.kind) }}<template v-if="item.source"> · {{ item.source }}</template> · {{ item.definition.criteria.length }} criteria · {{ item.runs.length }} {{ item.runs.length === 1 ? 'run' : 'runs' }}</div>
                <p v-if="item.definition.description" class="s card-blurb">{{ item.definition.description }}</p>
              </div>
            </a>
          </div>
        </template>
        <template #grid>
          <DataGrid :columns="RUBRIC_COLUMNS" :rows="shownRubrics" :row-key="item => item.id" :caption="shownRubrics.length + (shownRubrics.length === 1 ? ' rubric' : ' rubrics')" leaf-noun="rubrics" height="none" />
        </template>
      </CollectionView>
    </template>

    <template v-else-if="mode === 'rubric' && rubric">
      <PageHeader :title="rubricTitle(rubric.definition.name)" :description="rubric.definition.description ?? undefined" heading="h2">
        <template #meta>
          <p class="assessment-muted">Subject · {{ kindTitle(data, rubric.definition.kind) }}<template v-if="rubric.source"> · {{ rubric.source }}</template></p>
          <ul v-if="links.length" class="assessment-list assessment-doc-links assessment-meta" aria-label="Rubric documentation">
            <li v-for="link in links" :key="link.url"><a :href="link.url">{{ link.title }}</a></li>
          </ul>
        </template>
      </PageHeader>
      <div class="assessment-detail-grid">
        <SectionCard title="Rubric criteria" heading="h3">
          <ol class="assessment-criteria">
            <li v-for="criterion in rubric.definition.criteria" :key="criterion.name">
              <strong>{{ criterion.question }}</strong>
              <p v-if="criterion.guidance">{{ criterion.guidance }}</p>
            </li>
          </ol>
        </SectionCard>
        <aside>
          <SectionCard title="Rubric quality" heading="h3">
            <AssessmentScores :data="data" :scores="rubric.scores" :card-href="cardHref" :rule-href="ruleHref" />
          </SectionCard>
          <SectionCard v-if="coverage" title="Writing review coverage" heading="h3">
            <p>{{ coverage.eligible }} applicable visible pages</p>
            <ul>
              <li v-for="(count, state) in coverage.counts" :key="state">{{ writingLabels[state] }} · {{ count }}</li>
            </ul>
            <p v-if="coverage.unavailable">Scope unavailable for {{ coverage.unavailable }} visible pages.</p>
          </SectionCard>
          <SectionCard title="Runs for this rubric" heading="h3">
            <a v-if="rubric.runs.length" :href="filteredHref(rubric.id)">View {{ rubric.runs.length }} {{ rubric.runs.length === 1 ? 'run' : 'runs' }}</a>
            <p v-else class="assessment-muted">No published runs yet.</p>
          </SectionCard>
        </aside>
      </div>
    </template>

    <template v-else-if="mode === 'assessment' && run">
      <PageHeader :title="runTitle" heading="h2">
        <template #meta>
          <p class="assessment-kicker">{{ run.isReview ? "Review" : "Assessment" }} against the
            <template v-if="rubricChanged">{{ runRubric }} rubric · the recorded revision differs from the <a :href="view('rubric', run.rubricId)">current rubric</a></template>
            <a v-else-if="run.rubricId" :href="view('rubric', run.rubricId)">{{ runRubric + " rubric" }}</a>
            <template v-else>{{ run.rubricName ? runRubric + " rubric" : "a rubric this snapshot doesn't name" }}</template>
          </p>
          <div class="assessment-meta">
            <span v-if="run.assessor">{{ run.isReview ? 'Reviewed by' : 'Assessed by' }} {{ run.assessor }}</span>
            <span v-if="run.at"><time :datetime="run.at">{{ runDate(run.at) }}</time><template v-if="!hasRunTime(run.at)"> · date only</template></span>
            <span v-if="run.source">Published by {{ run.source }}</span>
          </div>
        </template>
      </PageHeader>
      <div class="assessment-layout">
        <div class="assessment-main">
          <AssessmentSubject :data="(data as CatalogReport)" :id="run.subjectId" :subject="run.subject" :name="run.isReview ? undefined : run.subjectTitle" :review="run.isReview" />
          <SectionCard :key="run.id" :title="run.isReview ? 'Review verdict' : 'Verdict'" heading="h3" class="assessment-judgement">
            <div class="assessment-verdict-line">
              <p v-if="reviewQualification(run)" class="assessment-review-qualification">{{ reviewQualification(run) }}</p>
              <span class="assessment-muted">{{ run.isReview ? 'Recorded review verdict' : 'Assessment verdict' }}</span>
              <strong class="assessment-verdict" :data-verdict="reviewQualification(run) ? 'recorded' : run.verdict">{{ verdictLabel(run.verdict) }}</strong>
              <ValueProvenance v-if="trace" :label="run.isReview ? 'Review verdict' : 'Assessment verdict'" :trace="trace" />
              <span v-if="results.length" class="assessment-muted">{{ passed }} of {{ results.length }} criteria passed</span>
              <span v-if="run.reviewProvenance?.stale" class="assessment-muted">The assessment changed after this review.</span>
            </div>
            <details v-if="run.summary" class="assessment-summary" :open="run.verdict === 'fail'">
              <summary>{{ run.assessor ? 'Summary by ' + run.assessor : 'Assessment summary' }}</summary>
              <p>{{ run.summary }}</p>
            </details>
            <p v-if="!results.length" class="assessment-muted">Criterion results are unavailable in this snapshot.</p>
            <ul v-else class="assessment-list assessment-criteria">
              <li v-for="(result, i) in results" :key="i">
                <details :open="result.verdict !== 'pass'">
                  <summary class="assessment-row">
                    <strong>{{ result.name ? rubricTitle(result.name) : 'Criterion' }}</strong>
                    <span class="assessment-verdict" :data-verdict="result.verdict">{{ verdictLabel(result.verdict) }}</span>
                  </summary>
                  <p v-if="questions.has(result.name)" class="assessment-muted">{{ questions.get(result.name) }}</p>
                  <p>{{ result.reason }}</p>
                  <p v-if="result.suggestion"><strong>Suggested change</strong> {{ result.suggestion }}</p>
                </details>
              </li>
            </ul>
          </SectionCard>
          <SectionCard title="Evidence" heading="h3">
            <p v-if="!paths.length && !evidenceLinks.length" class="assessment-muted">No record path, citations, or links were published for this assessment.</p>
            <template v-else>
              <p class="assessment-muted">The record and the files it cites, as of the recorded snapshot; links come from criterion explanations.</p>
              <ul class="assessment-list assessment-doc-links">
                <li v-for="link in evidenceLinks" :key="link.url"><a :href="link.url">{{ link.title }}</a></li>
                <li v-for="path in paths" :key="path"><code>{{ path }}</code></li>
              </ul>
            </template>
          </SectionCard>
        </div>
        <aside class="assessment-aside">
          <SectionCard :title="rubricChanged ? 'Current rubric' : 'Rubric'" heading="h3">
            <p class="assessment-subject-name"><a v-if="run.rubricId" :href="view('rubric', run.rubricId)">{{ runRubric }}</a><span v-else>{{ runRubric }}</span></p>
            <p v-if="rubric?.definition.description" class="assessment-muted">{{ rubric.definition.description }}</p>
            <p v-if="rubric">{{ rubric.definition.criteria.length }} criteria · judges {{ kindTitle(data, rubric.definition.kind) }}</p>
            <ul v-if="links.length" class="assessment-list assessment-doc-links" aria-label="Rubric guidance">
              <li v-for="link in links" :key="link.url"><a :href="link.url">{{ link.title }}</a></li>
            </ul>
            <a v-if="run.rubricId" :href="filteredHref(run.rubricId)">Every run of this rubric</a>
          </SectionCard>
          <SectionCard title="Independent review" heading="h3" class="assessment-review-summary">
            <strong>{{ reviewState }}</strong>
            <p v-if="reviewState === unavailableReview" class="assessment-muted">This snapshot does not establish whether an independent reviewer checked the verdict.</p>
            <p v-if="review || run.reviewVerdict">
              <span v-if="review && review.verdict !== 'unknown'">Recorded verdict <strong>{{ verdictLabel(review.verdict) }}</strong></span>
              <span v-else-if="run.reviewVerdict">Recorded verdict <strong>{{ verdictLabel(run.reviewVerdict) }}</strong></span>
              <template v-if="review?.at"> · <time :datetime="review.at">{{ runDate(review.at) }}</time></template>
            </p>
            <p v-if="run.reviewState === 'stale' || run.sameAssessor" class="assessment-muted">
              <template v-if="run.reviewState === 'stale'">Stale review. The assessment changed after it was written.</template>
              <template v-if="run.sameAssessor"> Reviewed by the same assessor.</template>
            </p>
            <p v-else-if="run.isReview && run.rubricName === 'assessment-quality'" class="assessment-muted">This record is itself an assessment review.</p>
            <a v-if="review" :href="view('assessment', review.id)">Read the recorded review</a>
          </SectionCard>
        </aside>
      </div>
      <section v-if="run.scores.length" :class="['assessment-meta-band', { 'sk-meta-surface': run.scores.some(item => scorecardRole(item.definition) === 'meta') }]" aria-labelledby="assessment-meta-heading">
        <h3 id="assessment-meta-heading"><RoleMark v-if="run.scores.some(item => scorecardRole(item.definition) === 'meta')" role="meta" /> Is this record well-formed?</h3>
        <p class="assessment-muted">These checks rate how the assessment was recorded. A well-formed record can still have an incorrect verdict. See Independent review for the status of a second opinion.</p>
        <AssessmentScores :key="run.id" :data="data" :scores="run.scores" :card-href="cardHref" :rule-href="ruleHref" />
      </section>
    </template>

    <template v-else>
      <PageHeader title="Assessment page not found" description="This link has no match in the current snapshot." heading="h2" />
      <p><a :href="view('assessments')">Browse assessment runs</a></p>
    </template>
  </section>
</template>
