<script setup lang="ts">
/**
 * Inspect the evidence behind the published reader study and its limits.
 * @pageId overview.study
 * @audience reviewer
 * @task inspect-study
 * @alternative overview - Ordinary project checks cannot establish reader outcomes.
 */
import type { ReaderStudy } from "../types";
import { computed, ref } from "vue";
import { hrefTo } from "../lib/nav";
const props = defineProps<{ study: ReaderStudy }>();
const search = ref("");
const items = computed(() => props.study.backlog?.filter(item =>
  (item.id + " " + item.title).toLowerCase().includes(search.value.toLowerCase())) ?? []);
</script>
<template>
  <section class="study">
    <a :href="hrefTo('overview')">← Overview</a>
    <h2>Product &amp; design study</h2>
    <p>{{ study.name }}</p>
    <p>{{ study.audience }}</p>
    <div class="outcomes">
      <div><strong>{{ study.successes }} / {{ study.attempts }}</strong>Tasks completed</div>
      <div v-for="v in study.verdicts" :key="v.name"><strong>{{ v.status }}</strong>{{ v.name }}</div>
    </div>
    <p>{{ study.cautions }}</p>
    <h3>Reader ratings · out of four</h3>
    <p>Each score is the median of three independent reviewers. Four means effortless.</p>
    <div v-for="d in study.dimensions" :key="d.label" class="dimension">
      <span>{{ d.label }}</span>
      <div aria-hidden="true"><i :style="{width:d.before*25+'%'}"></i><i :style="{width:d.after*25+'%'}"></i></div>
      <b>{{ d.before }} → {{ d.after }}</b>
    </div>
    <p><a v-if="study.evidence.startsWith('https://')" :href="study.evidence">Read the tasks, disagreements and repairs</a></p>
    <template v-if="study.trials && Object.keys(study.trials).length">
      <h3>Agent skills · current report</h3>
      <p><span v-for="(count, state) in study.trials" :key="state">{{ count }} {{ state }} · </span>
        <a :href="hrefTo('scorecard/review-skill')">Review the evidence</a></p>
      <p>A successful exercise supports the tested task. It cannot tell us whether an agent would have done as well without the skill.</p>
    </template>
    <details v-if="study.backlog">
      <summary>Decision review · {{ study.backlog.length }} historical records await classification</summary>
      <p>These decisions earn no credit. Check what still applies before writing a new guard.</p>
      <input v-model="search" type="search" aria-label="Find an unclassified decision" placeholder="Filter by title or decision ID" />
      <p role="status">{{ items.length }} matching records</p>
      <ul><li v-for="item in items" :key="item.id"><a :href="hrefTo('entity/' + encodeURIComponent(item.id))">{{ item.title }}</a></li></ul>
    </details>
  </section>
</template>
<style scoped>
.study {max-width:62rem;overflow-wrap:anywhere}
.outcomes {display:grid;grid-template-columns:repeat(auto-fit,minmax(132px,1fr));gap:14px}
.outcomes div {border-top:2px solid var(--line);padding-block:12px}
strong {display:block;font-size:1.6rem;text-transform:capitalize}
.dimension {display:grid;gap:12px;grid-template-columns:1fr 35% 4rem;align-items:center;padding:9px 0;border-bottom:1px solid var(--line)}
i {display:block;height:6px;margin:3px 0;background:var(--muted)}
i+i {background:currentColor}
</style>
