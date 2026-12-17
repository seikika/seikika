<script setup lang="ts">
/**
 * Identify differences and gaps between two publications under matching rules.
 * @pageId federation.pair
 * @audience maintainer
 * @task compare-publications
 * @alternative overview.practices - The aggregate shows broad patterns but cannot attribute differences to two selected sources.
 */
import PublicationTrace from "./PublicationTrace.vue";
import { computed } from "vue";
import type { CatalogReport } from "../types";
import type { Query } from "../lib/routes";
import { checkLink, entityPath, labels, link } from "../lib/federation-directory";
import { chooseSource, compareSources, pairSummary } from "../lib/publication-comparison";
import { kindTitle } from "../lib/kind-title";
import { plural } from "../lib/words";
import type { Comparison } from "../model/comparison";
import RuleEvidence from "./RuleEvidence.vue";
import DirectoryPager from "./DirectoryPager.vue";
import PracticeBar from "./PracticeBar.vue";

const props = defineProps<{ pair: Comparison; data: CatalogReport; query: Query }>();
const sections = computed(() => [
  { title:"Different results", rows:props.pair.rows.filter(row => row.different) },
  { title:plural(props.pair.variants / 2,"rule") + " with different definitions", rows:props.pair.rows.filter(row => row.variant) },
  { title:"Results on one side only", rows:props.pair.rows.filter(row => !row.shared && !row.variant) },
  { title:"Same result counts", rows:props.pair.rows.filter(row => row.shared && !row.different) },
]);
const scope = computed(() => props.query.scope ?? "");
// A portal identifier can be opaque. Shorten the displayed title only if
// its first segment still distinguishes the two sources.
const names = computed(() => {
  const titles = props.pair.sources.map(([,s]) => s.title);
  const short = titles.map(t => t.split(" · ")[0].trim());
  if (short.every(Boolean) && short[0] !== short[1]) return short;
  return titles[0] !== titles[1] ? titles : props.pair.sources.map(([key,s]) => s.title + " · " + key);
});
const summary = computed(() => pairSummary(props.pair,names.value));
const activeVariant = computed(() => props.pair.rows.find(row => row.card === props.query.card && row.key === props.query.rule)?.variant);
const active = computed(() => props.pair.detail);
const sides = computed(() => active.value?.sides ?? []);
const pageLink = (options:Record<string,string>) => checkLink(active.value!.card,active.value!.key,{
  left:props.pair.sources[0][0], right:props.pair.sources[1][0], scope:scope.value,...options
});
</script>

<template>
  <div v-if="query.card" class="pair">
    <a :href="compareSources(pair.sources[0][0],pair.sources[1][0],scope)">← Back to comparison</a>
    <template v-if="active">
      <h2>{{ active.title }}</h2>
      <p v-if="active.description">{{ active.description }}</p>
      <p v-if="active.when">Applies when <code>{{ active.when }}</code></p>
      <p>{{ active.rule.basis === 'judged' ? 'Judged' : 'Measured' }} against <code>{{ active.rule.check }}</code></p>
      <div class="columns glance">
        <div v-for="({total,counts,common},i) in sides" :key="i">
          <small>{{ names[i] }}</small>
          <PracticeBar v-if="total" :counts="counts" />
          <span v-else-if="activeVariant">Different definition · <a :href="checkLink(activeVariant.card,active.key,{scope,left:pair.sources[0][0],right:pair.sources[1][0]})">Inspect its results →</a></span>
          <span v-else>No result published</span>
          <div v-if="common">{{ common.field }} = {{ common.value }}{{ total > 1 ? ' on every record' : '' }}</div>
          <PublicationTrace :trace="pair.traces[i]" />
        </div>
      </div>
      <div class="columns evidence">
        <section v-for="{key,source,total,pager} in sides" :key="key" class="fd-panel">
          <h3><a :href="link('overview',{source:key,scope})">{{ source.title }}</a></h3>
          <small v-if="pair.sources[0][1].title === pair.sources[1][1].title">{{ key }}</small>
          <p v-if="!total && activeVariant">This source published a different definition of the same rule.</p>
          <p v-else-if="!total">No result published for this definition. Check the publication’s scope before drawing a conclusion.</p>
          <p v-if="total > 1">{{ plural(total,'result') }} · Page {{ pager.page }} of {{ pager.pages }}</p>
          <article v-for="item in pager.rows" :key="item.id">
            <strong><i :data-state="item.state" />{{ labels[item.state] }}</strong>
            <a :href="link(entityPath(item.id),{scope})">{{ item.label }}</a>
            <RuleEvidence :group="active" :item="item" />
            <p v-if="item.state === 'skipped' || item.state === 'unknown'"><strong>Check the evidence</strong> · Confirm the scope and look for missing inputs. {{ active.rule.fix }}</p>
          </article>
          <a v-if="total" :href="link('rule/'+encodeURIComponent(pager.rows[0].card)+'/'+encodeURIComponent(active.key),{scope,panel:'definition'})">Read the published rule →</a>
        </section>
      </div>
      <DirectoryPager :pager="sides[0].pager.pages >= sides[1].pager.pages ? sides[0].pager : sides[1].pager" :change="pageLink" />
    </template>
    <h2 v-else>This check has no results in the selected pair.</h2>
  </div>
  <div v-else class="pair">
    <div class="fd-between">
      <h2>Compare publications</h2>
      <a :href="link('overview',{view:'practices',scope})">All published checks</a>
    </div>
    <template v-if="pair.shared">
      <p><strong>{{ plural(pair.shared,'shared check') }}</strong> · {{ pair.different }} with different result counts · {{ pair.rows.length - pair.shared - pair.variants }} reported on one side only</p>
      <ul v-if="summary && !pair.variants" class="outcomes"><li v-for="line in summary" :key="line">{{ line }}</li></ul>
    </template>
    <p v-else-if="!pair.variants">No shared checks have results in both publications.</p>
    <p v-if="pair.variants">The same rule name appears under different requirements. Compare the definitions before acting.</p>
    <div class="columns sources">
      <div v-for="([key,s],i) in pair.sources" :key="key">
        <a :href="link('overview',{source:key,scope})">{{ s.title }}</a>
        <small v-if="pair.sources[0][1].title === pair.sources[1][1].title">{{ key }}</small>
        <PracticeBar v-if="pair.rows.length === 1 && pair.shared" :counts="pair.rows[0].counts[i]" />
        <PublicationTrace :trace="pair.traces[i]" />
        <small v-if="s.commit">Commit {{ s.commit.slice(0,12) }}</small>
        <small v-else-if="s.digest">Artifact {{ s.digest.slice(0,12) }}</small>
        <small v-else>No revision supplied</small>
        <a :href="i ? chooseSource(pair.sources[0][0],scope) : link('overview',{view:'sources',scope,right:pair.sources[1][0]})" :aria-label="'Replace '+s.title">Replace</a>
      </div>
    </div>
    <p class="fd-small">Only matching definitions share a row. “Not evaluated” means skipped. “Unknown” means no verdict. Neither counts as a failure.</p>
    <template v-for="section in sections" :key="section.title">
      <div v-if="section.rows.length" class="category">
        <h3>{{ section.title }} · {{ section.rows[0].variant ? plural(section.rows.length,"definition") : section.rows.length }}</h3>
        <a v-for="{card,key,title,kind,counts,variant} in section.rows" :key="JSON.stringify([card,key])"
           class="comparison" :href="checkLink(card,key,{scope,left:pair.sources[0][0],right:pair.sources[1][0]})">
          <div><strong>{{ title }} →</strong><small>{{ kindTitle(data,kind) }}</small>
            <template v-if="variant">
              <small>{{ names[variant.side] }} · {{ variant.difference }}<template v-if="variant.version"> · {{ variant.version }}</template></small>
              <code>{{ variant.check }}</code>
              <small v-if="variant.when">Applies when {{ variant.when }}</small>
            </template>
          </div>
          <div v-for="(side,i) in counts" :key="i" class="cell">
            <small>{{ names[i] }}</small>
            <PracticeBar v-if="Object.values(side).some(Boolean)" :counts="side" />
            <span v-else class="missing">{{ variant ? "Uses a different definition" : "No result published" }}</span>
          </div>
        </a>
      </div>
    </template>
    <p v-if="!pair.rows.length">Neither source published rule results in this scope. Try another publication.</p>
  </div>
</template>

<style scoped>
.outcomes { padding-left:1.3rem; margin-block:.6rem; }
.glance { padding-block:.7rem; }
.glance small { margin-bottom:.35rem; }
.category h3 { margin-top:1.2rem; }
.pair > a,.evidence a { display:inline-block; min-height:32px; }
.evidence .fd-panel { margin-block:.65rem; padding:1rem; }
.evidence h3 { margin:0; font-size:1.12rem; }
.evidence article { padding-block:.6rem; border-top:1px solid var(--line); }
.evidence article > strong { display:block; }
@container directory (max-width:46rem) { .columns.evidence { grid-template-columns:minmax(0,1fr); } }
.pair small { display:block; font-size:.875rem; color:var(--muted); font-weight:450; }
.columns,.comparison { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:.65rem 1rem; }
.sources { background:var(--color-tint); padding:.85rem 1rem; border-radius:.75rem; margin-block:1rem; }
.sources a { display:inline-block; min-height:28px; }
.sources a:last-child { font-size:.9rem; padding-top:.3rem; }
.comparison { grid-template-columns:minmax(0,1.3fr) repeat(2,minmax(0,1fr)); align-items:start; text-decoration:none; border-top:1px solid var(--line); padding:1rem .5rem; }
.comparison:hover,.comparison:focus-visible { background:var(--color-accent-bg); }
.comparison code { display:inline-block; margin-top:.3rem; color:var(--fg); }
.comparison strong { text-decoration:underline; text-underline-offset:.2em; }
.cell { color:var(--fg); font-weight:500; min-width:0; }
.cell small { margin-bottom:.4rem; }
.missing { font-size:.9rem; }
@container directory (max-width:46rem) {
  .comparison { grid-template-columns:repeat(2,minmax(0,1fr)); padding:.85rem 0; align-items:start; }
  .comparison > div:first-child { grid-column:1/-1; }
  .sources { padding:.7rem; }
  .columns.sources,.columns.glance { grid-template-columns:minmax(0,1fr); }
  .pair :deep(.fd-key span) { white-space:normal; }
}
</style>
