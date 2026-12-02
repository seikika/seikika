<script setup lang="ts">
import { computed, ref, watch } from "vue";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import LevelBadge from "@seikika/ui/components/LevelBadge.vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import { scorecardRole } from "@seikika/ui/standard-role";
import PageHeader from "@seikika/ui/components/PageHeader.vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { useGridView } from "@seikika/ui/grid-view";
import AssessmentScores from "./AssessmentScores.vue";
import { assessmentColumns, assessmentRowKey, assessmentRows } from "./lib/assessment-grid";
import { assessmentIndex, hasRunTime, reviewQualification, rubricTitle, ruleProgress, runDate, uniqueLinks, verdictLabel, type AssessmentFilters } from "./lib/assessments";
import { writingCoverage, writingLabels } from "./lib/writing-review";
import { kindTitle } from "./lib/kind-title";
import type { ReportData } from "./types";
import "./assessments.css";

const props = defineProps<{
  data: ReportData;
  mode: "assessments" | "assessment" | "rubrics" | "rubric";
  id?: string;
  filters?: AssessmentFilters;
}>();

const index = computed(() => assessmentIndex(props.data));
const rubrics = computed(() => index.value.rubrics);
const runs = computed(() => index.value.runs);
const run = computed(() => runs.value.find(item => item.id === props.id));
const review = computed(() => runs.value.find(item => item.id === run.value?.reviewId));
const metaScore = computed(() => run.value?.scores.find(item => item.name.split("/").at(-1) === "meta-assessment")
  ?? run.value?.scores.find(item => item.name.split("/").at(-1) !== "review-assessment"));
const reviewScore = computed(() => run.value?.scores.find(item => item.name.split("/").at(-1) === "review-assessment"));
const reviewState = computed(() => {
  if (run.value?.isReview && run.value.rubricName === "assessment-quality") return "Reviews stop here";
  if (run.value?.reviewState === "stale" || run.value?.sameAssessor) return "No current independent review";
  if (run.value?.reviewVerdict) return "Current independent review";
  if (review.value) return "Independence unverified";
  return run.value?.reviewState === "missing" ? "No review recorded" : "Review status unavailable";
});
const rubric = computed(() => rubrics.value.find(item => item.id === (props.mode === "assessment" ? run.value?.rubricId : props.id)));
const encode = encodeURIComponent;
function view(mode: "assessments" | "assessment" | "rubrics" | "rubric", id?: string) {
  return "#" + mode + (id ? "/" + encode(id) : "");
}
const cardHref = (id: string) => "#scorecard/" + encode(id);
const ruleHref = (card: string, rule: string) => "#rule/" + encode(card) + "/" + encode(rule);
const subjectHref = (id: string) => runs.value.some(item => item.id === id)
  ? view("assessment", id)
  : "#entity/" + encode(id);
const filteredHref = (id: string) => view("assessments") + "?rubric=" + encode(id);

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
  const current = new URL(location.href);
  const params = new URLSearchParams();
  for (const [key, value] of [["rubric", selected.value], ["verdict", selectedVerdict.value], ["q", query.value]]) {
    if (value) params.set(key, value);
    else params.delete(key);
  }
  current.hash = "assessments" + (params.size ? "?" + params : "");
  history.replaceState(history.state, "", current);
});
const filtered = computed(() => {
  const term = query.value.trim().toLowerCase();
  return runs.value.filter(item =>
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
const questions = computed(() => new Map(rubric.value?.definition.criteria.map(criterion => [criterion.name, criterion.question])));
const coverage = computed(() => rubric.value && writingCoverage(props.data, rubric.value.id));
const links = computed(() => uniqueLinks(rubric.value?.definition.links ?? []));
const evidenceLinks = computed(() => uniqueLinks([
  ...results.value.flatMap(result =>
    [...result.reason.matchAll(/https?:\/\/[^\s`<>"']+/g)].map(([url]) => ({ url: url.replace(/[.,);\]]+$/, "") }))),
]));
const paths = computed(() => [...new Set([run.value?.path, ...(run.value?.citations ?? [])].filter(Boolean))]);
const runTitle = computed(() => {
  const item = run.value;
  if (!item?.subjectTitle) return item?.isReview ? "Assessment review" : "Assessment";
  if (!item.isReview) return item.subjectTitle;
  return (item.reviewProvenance?.stale ? "Historical review of " : "Review of ") + item.subjectTitle;
});
const runRubric = computed(() => run.value?.rubricName ? rubricTitle(run.value.rubricName) : "Rubric unavailable");
</script>

<template>
  <section class="assessment-view">
    <nav v-if="mode === 'assessment' || mode === 'rubric'" aria-label="Assessment breadcrumb" class="assessment-breadcrumb">
      <a :href="view('assessments')">Assessments</a>
      <template v-if="mode === 'rubric'"><span aria-hidden="true">/</span><a :href="view('rubrics')">Rubrics</a></template>
    </nav>

    <template v-if="mode === 'assessments' || mode === 'rubrics'">
      <PageHeader title="Assessments" heading="h2" />
      <nav class="assessment-nav" aria-label="Assessment views">
        <a :href="view('assessments')" :aria-current="mode === 'assessments' ? 'page' : undefined">Recent runs <span>{{ runs.length }}</span></a>
        <a :href="view('rubrics')" :aria-current="mode === 'rubrics' ? 'page' : undefined">Rubrics <span>{{ rubrics.length }}</span></a>
      </nav>
    </template>

    <template v-if="mode === 'assessments'">
      <SectionCard v-if="!runs.length" title="No assessment runs yet" heading="h3">
        <p v-if="rubrics.length">Browse the rubrics to see what this portal is ready to assess.</p>
        <p v-else>This portal has no published assessment results or rubrics in this snapshot.</p>
        <a v-if="rubrics.length" :href="view('rubrics')">Browse rubrics</a>
      </SectionCard>
      <section v-else class="seikika-section" aria-label="Recent runs">
        <p v-if="failingSummary" class="assessment-tally">{{ failingSummary }}</p>
        <p v-if="latestSummary" class="assessment-muted">{{ latestSummary }}</p>
        <div class="assessment-filters">
          <label>Search runs <input v-model="query" type="search" placeholder="Subject, rubric or assessor"></label>
          <label v-if="rubrics.length">Rubric
            <select v-model="selected">
              <option value="">All rubrics</option>
              <option v-for="item in rubrics" :key="item.id" :value="item.id">{{ rubricTitle(item.definition.name) }}{{ item.source ? ' · ' + item.source : '' }}</option>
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
      <SectionCard title="Rubrics" heading="h3">
        <p v-if="!rubrics.length">This snapshot has no rubric definitions.</p>
        <ul v-else class="assessment-list assessment-rubrics">
          <li v-for="item in rubrics" :key="item.id">
            <div class="assessment-row">
              <div class="assessment-row-main">
                <a class="assessment-primary" :href="view('rubric', item.id)">{{ rubricTitle(item.definition.name) }}</a>
                <p class="assessment-muted">{{ kindTitle(data, item.definition.kind) }}<template v-if="item.source"> · {{ item.source }}</template></p>
              </div>
              <div class="assessment-muted">{{ item.definition.criteria.length }} criteria · {{ item.runs.length }} {{ item.runs.length === 1 ? 'run' : 'runs' }}</div>
            </div>
            <p v-if="item.definition.description">{{ item.definition.description }}</p>
          </li>
        </ul>
      </SectionCard>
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
            <AssessmentScores :scores="rubric.scores" :card-href="cardHref" :rule-href="ruleHref" />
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
          <div class="assessment-meta">
            <a v-if="run.rubricId" :href="view('rubric', run.rubricId)">{{ runRubric }} rubric</a>
            <span v-else>{{ runRubric }}</span>
            <a v-if="run.subjectId" :href="subjectHref(run.subjectId)" :title="run.subject">{{ run.isReview ? 'Open reviewed assessment' : 'Open assessed subject' }}</a>
            <span v-if="run.source">Published by {{ run.source }}</span>
            <span v-if="run.assessor">{{ run.isReview ? 'Reviewed by' : 'Assessed by' }} {{ run.assessor }}</span>
          </div>
        </template>
      </PageHeader>
      <div class="assessment-result" :class="{ 'assessment-result-review': run.isReview }" aria-label="Assessment outcome summary" role="group">
        <div>
          <span class="assessment-muted">{{ run.isReview ? 'Recorded review verdict' : 'Assessment verdict' }}</span>
          <p v-if="reviewQualification(run)" class="assessment-review-qualification">{{ reviewQualification(run) }}</p>
          <strong class="assessment-verdict" :data-verdict="reviewQualification(run) ? 'recorded' : run.verdict">{{ verdictLabel(run.verdict) }}</strong>
          <p v-if="run.reviewProvenance?.stale" class="assessment-muted">The assessment changed after this review.</p>
          <p v-if="results.length">{{ passed }} of {{ results.length }} criteria passed</p>
          <p v-if="run.at" class="assessment-muted">
            <time :datetime="run.at">{{ runDate(run.at) }}</time><span v-if="!hasRunTime(run.at)"> · date only</span>
          </p>
          <p v-else class="assessment-muted">Date unavailable</p>
        </div>
        <div>
          <span class="assessment-muted">Scorecard checks</span>
          <p v-if="[metaScore, reviewScore].some(item => item && scorecardRole(item.definition) === 'meta')" class="assessment-muted">These levels are meta-standards. Gold means the assessment record is well-formed, not that its verdict is right.</p>
          <div v-for="item in [metaScore, reviewScore].filter(item => item != null)" :key="item.name" class="assessment-score-summary">
            <span><RoleMark v-if="scorecardRole(item.definition)" :role="scorecardRole(item.definition) || 'standard'" /> {{ item.definition.title || rubricTitle(item.name) }}</span>
            <p><LevelBadge :level="item.score.level" /><span v-if="ruleProgress(item.score)" class="assessment-muted"> · {{ ruleProgress(item.score) }}</span></p>
          </div>
          <p v-if="!metaScore && !reviewScore">No scores available</p>
        </div>
        <div class="assessment-review-summary">
          <span class="assessment-muted">Review of this assessment</span>
          <strong>{{ reviewState }}</strong>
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
        </div>
      </div>
      <details v-if="run.summary" class="assessment-summary" :open="run.verdict === 'fail'">
        <summary>{{ run.assessor ? 'Summary by ' + run.assessor : 'Assessment summary' }}</summary>
        <p>{{ run.summary }}</p>
      </details>
      <div class="assessment-detail-grid">
        <SectionCard :key="run.id" title="Criterion results" heading="h3">
          <p v-if="!results.length" class="assessment-muted">Criterion results are unavailable in this snapshot.</p>
          <ul v-else class="assessment-list assessment-criteria">
            <li v-for="(result, i) in results" :key="i">
              <details :open="i === 0 && result.verdict === 'fail'">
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
        <aside>
          <SectionCard title="Assessment record and citations" heading="h3">
            <p v-if="!paths.length && !evidenceLinks.length" class="assessment-muted">No record path, citations, or links were published for this assessment.</p>
            <template v-else>
              <p class="assessment-muted">Paths refer to the recorded snapshot; links come from criterion explanations.</p>
              <ul class="assessment-list assessment-doc-links">
                <li v-for="link in evidenceLinks" :key="link.url"><a :href="link.url">{{ link.title }}</a></li>
                <li v-for="path in paths" :key="path"><code>{{ path }}</code></li>
              </ul>
            </template>
          </SectionCard>
          <SectionCard v-if="links.length" title="Rubric guidance" heading="h3">
            <ul class="assessment-list assessment-doc-links">
              <li v-for="link in links" :key="link.url"><a :href="link.url">{{ link.title }}</a></li>
            </ul>
          </SectionCard>
          <SectionCard title="Assessment quality scorecards" heading="h3">
            <AssessmentScores :key="run.id" :scores="run.scores" :card-href="cardHref" :rule-href="ruleHref" />
          </SectionCard>
        </aside>
      </div>
    </template>

    <template v-else>
      <PageHeader title="Assessment page not found" description="This link has no match in the current snapshot." heading="h2" />
      <p><a :href="view('assessments')">Browse assessment runs</a></p>
    </template>
  </section>
</template>
