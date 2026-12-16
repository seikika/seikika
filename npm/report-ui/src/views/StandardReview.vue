<script setup lang="ts">
/**
 * Inspect the evidence for a single definition and share a failed quality check.
 * @pageId overview.standards.detail
 * @audience author
 * @task inspect-standard
 * @alternative overview.standards - An index of definitions shows their totals.
 */
import { inject, computed, useId } from "vue";
import { shareView } from "../lib/share-view";
import { useIdentity } from "../lib/snapshot-identity";
import { labels, mapHref, mapRoute } from "../lib/briefing";
import { guideHref, scopedHref } from "../lib/guide";
import { catalogEntityPath, type Query } from "../lib/routes";
import { title } from "../lib/rings";
import { ruleTitle } from "../lib/rules";
import type { StandardReview } from "../lib/standard-review";
import type { CatalogReport } from "../types";
import RichText from "../components/RichText.vue";

const props = defineProps<{ data: CatalogReport; item: StandardReview; query: Query; inline?: boolean }>();
// Follow only published relationships. A rubric name alone cannot identify
// which assessment concerns this definition. Multiple edges can refer to one run.
const assessments = computed(() => {
  const edges = props.data.entities?.[props.item.id]?.relations?.in ?? [];
  return [...new Set(edges.map(edge => edge.from))].flatMap(id => {
    if (props.data.metaDetails?.[id]?.kind !== "Assessment") return [];
    const fields = props.data.entities?.[id]?.fields;
    const label = typeof fields?.rubric === "string" ? fields.rubric : id;
    const failing = Array.isArray(fields?.failing) ? fields.failing : [];
    const verdict = typeof fields?.verdict === "string" ? fields.verdict : "";
    return [{id,label,failing,verdict,at:typeof fields?.at === "string" ? fields.at : ""}];
  });
});
const prefix = useId();
const groups = computed(() => props.item.reviews.map((review,i) => {
  const checks = review.checks.map((check,j) => ({
    ...check, anchor:prefix + "-" + i + "-" + j,
    // Matching names establish overlap, not which assessment decided a check.
    related: check.outcome === "fail" ? assessments.value.filter(run =>
      check.evidence.some(line => run.failing.includes(line))) : [],
  }));
  const failed = checks.filter(c => c.outcome === "fail");
  const passed = checks.filter(c => c.outcome === "pass");
  const other = checks.filter(c => c.outcome !== "pass");
  const shared = failed.length > 1 ? [...new Set(failed[0].evidence)].filter(line =>
    failed.every(c => c.evidence.includes(line))) : [];
  return { ...review, failed, passed, shared, sections:[
    {fold:false,rows:other}, {fold:true,rows:passed},
  ].filter(section => section.rows.length) };
}));
function inspect(anchor:string) {
  const check = document.getElementById(anchor);
  if (!(check instanceof HTMLDetailsElement)) return;
  check.open = true;
  check.querySelector("summary")?.focus({preventScroll:true});
  check.scrollIntoView({block:"center"});
}
const share = inject(shareView);
const digest = useIdentity();
const parent = computed(() => props.item.parent && props.data.metaDetails &&
  Object.keys(props.data.metaDetails).find(id => {
    const detail = props.data.metaDetails[id];
    return detail.kind === "Scorecard" && detail.name === props.item.parent;
  }));
</script>

<template>
  <article>
    <h3 v-if="!inline">{{ item.part === "rule" ? "Rule" : "Scorecard" }} · {{ item.label }}</h3>
    <div v-if="!inline">{{ item.id }}</div>
    <p v-if="item.totals.total">{{ item.totals.pass }} of {{ item.totals.total }} checks passed on this definition.</p>
    <div v-if="item.totals.fail || groups.length > 1" class="ratings">
      <div v-for="group in groups" :key="group.name">
        <strong>{{ title(data, group.name) }}</strong> · {{ group.pending ? "Review pending" : group.level }}
        <div v-if="group.failed.length" class="failed-links">
          <span>Failed</span>
          <button v-for="check in group.failed" :key="check.rule" type="button" class="link"
            :aria-controls="check.anchor" @click="inspect(check.anchor)">{{ ruleTitle(group.name,check.rule) }}</button>
        </div>
        <p v-if="group.shared.length" class="overlap">The {{ group.failed.length }} failed checks in this group cite the same {{ group.shared.length === 1 ? "item" : group.shared.length + " items" }} · {{ group.shared.join(", ") }}</p>
      </div>
    </div>
    <div v-if="assessments.length">
      <a v-for="run in assessments" :key="run.id" class="assessment-link"
        :href="scopedHref(catalogEntityPath(data,run.id),query.scope)">Read assessment · {{ run.label }}{{ run.verdict ? " · " + run.verdict : "" }}{{ run.at ? " · " + run.at : "" }} →</a>
    </div>
    <p class="definition-links"><a v-if="!inline" :href="scopedHref(catalogEntityPath(data,item.id)+'?panel=definition',query.scope)">Open definition →</a>
      <a v-else :href="guideHref('standards',query,{entity:item.id})">Compare with other definitions →</a>
      <a v-if="parent" :href="guideHref('standards',query,{entity:parent})">Review parent scorecard · {{ item.description || item.parent }}</a>
    </p>
    <p v-if="!item.totals.total">No applicable quality results here. The quality of this definition is unknown.</p>
    <section v-for="review in groups" :key="review.name">
      <h4>{{ title(data,review.name) }} · {{ review.pending ? "Review pending" : review.level }}</h4>
      <p>{{ review.passed.length }} of {{ review.checks.length }} checks passed
        <span v-if="review.excluded"> · {{ review.excluded }} excluded</span></p>
      <component :is="section.fold ? 'details' : 'div'" v-for="section in review.sections" :key="String(section.fold)">
        <summary v-if="section.fold">Passed checks ({{ section.rows.length }})</summary>
        <details v-for="check in section.rows" :id="check.anchor" :key="check.rule" :open="check.outcome !== 'pass'">
          <summary>{{ labels[check.outcome] }} · {{ ruleTitle(review.name,check.rule) }}</summary>
          <p v-if="check.outcome === 'vacuous'">No assessment establishes that this requirement holds.</p>
          <p v-else-if="check.outcome === 'unknown'">The check did not run. Quality remains unknown.</p>
          <template v-else>
            <p v-if="check.definition?.rationale"><RichText :text="check.definition.rationale" /></p>
            <p v-for="(line,i) in check.evidence" :key="i">{{ line }}</p>
            <p v-if="!check.evidence.length">The evaluator supplied the result without a separate evidence note.</p>
          </template>
          <p v-if="check.outcome === 'fail' && check.definition?.fix"><b>How to improve it</b> · <RichText :text="check.definition.fix" /></p>
          <a v-for="run in check.related" :key="run.id" class="assessment-link"
            :href="scopedHref(catalogEntityPath(data,run.id),query.scope)">Assessment with matching criteria · {{ run.label }}{{ run.at ? " · " + run.at : "" }} →</a>
          <button v-if="share && check.outcome === 'fail'" type="button" class="sk-button" data-size="sm"
            aria-haspopup="dialog" :disabled="digest === undefined" @click="share({
              route:mapRoute({scope:query.scope,role:'meta'},review.name,check.outcome,check.rule,1,item.id),
              label:[title(data,review.name),ruleTitle(review.name,check.rule),labels[check.outcome],item.id].join(' · '),
            })">Share finding</button>
          <a :href="mapHref({scope:query.scope,role:'meta'},review.name,check.outcome,check.rule,1,item.id)">Inspect this check and its scope →</a>
        </details>
      </component>
    </section>
  </article>
</template>

<style scoped>
article { max-width:76ch; }
h3,h4 { font-weight:650; color:var(--fg); text-transform:none; letter-spacing:-.015em; font-size:20px; margin:1.2rem 0 .35rem; }
h4 { font-size:18px; }
.assessment-link { display:flex; width:fit-content; }
.ratings { display:grid; gap:8px; margin-block:8px; }
.ratings > div { padding-left:12px; border-left:3px solid var(--color-line); }
.failed-links { display:flex; flex-wrap:wrap; gap:0 10px; align-items:center; }
.failed-links button { min-height:32px; text-align:left; margin:0; }
.overlap { font-size: .94rem; }
.definition-links { display:flex; flex-wrap:wrap; gap:6px 14px; }
button { margin-right:12px; }
a { display:inline-flex; align-items:center; min-height:36px; }
details { border-top:1px solid var(--line); padding:0 12px; }
details[open] { background:var(--color-tint); padding-bottom:8px; }
summary { font-weight:600; cursor:pointer; padding:12px 0; }
p { margin:.35rem 0 .8rem; }
</style>
