<script setup lang="ts">
import { computed } from "vue";
import { decisionGroups } from "../lib/verification";
import { kindListPath } from "../lib/routes";
import { hrefTo } from "../lib/nav";
import type { CatalogReport } from "../types";

const props = defineProps<{ data: CatalogReport; kind?: string }>();
const sections = computed(() => (props.kind ? [props.kind] : Object.keys(props.data.catalog ?? {}))
  .map(kind => ({ kind, groups: decisionGroups(props.data, kind) })).filter(s => s.groups.length));
</script>

<template>
  <section v-for="s in sections" :key="s.kind" class="verification-summary card">
    <div class="vs-caption">
      <b>OpenClauseSpec · {{ kind ? "All subjects before filters" : "Verified obligations" }}</b>
      <a v-if="!kind" :href="hrefTo(kindListPath(s.kind, undefined, data.kinds) + '?view=cards')">Inspect decisions →</a>
    </div>
    <div v-for="{ rule, counts } in s.groups.slice(0, kind ? s.groups.length : 1)" :key="rule.clause + rule.edition + rule.roster" class="vs-rule">
      <strong v-if="counts.pass + counts.fail + counts.unknown">{{ counts.pass }} of {{ counts.pass + counts.fail + counts.unknown }} in scope passed</strong>
      <strong v-else>No subjects in scope</strong>
      <p>{{ rule.obligation }}</p>
      <span v-if="s.groups.length > 1" class="sub">{{ rule.clause }} · edition {{ rule.edition.slice(0, 12) }} · roster {{ rule.roster.slice(0, 12) }}</span>
      <ul>
        <li>{{ counts.pass }} passed</li><li>{{ counts.fail }} failed</li>
        <li>{{ counts.unknown }} unknown</li><li>{{ counts.not_applicable }} exempt (excluded)</li>
      </ul>
    </div>
    <p v-if="!kind && s.groups.length > 1">Showing one of {{ s.groups.length }} groups.</p>
  </section>
</template>

<style scoped>
.verification-summary{padding:16px 20px;margin:0 0 16px;overflow-wrap:anywhere}
.vs-caption,ul{display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:6px 16px;font-size:14px}
.vs-caption b{color:var(--muted);font-size:13px}
.vs-rule{padding-top:8px}
strong{font-size:clamp(20px,3vw,28px);line-height:1.25}
p{margin:4px 0 8px;max-width:68ch}
ul{justify-content:flex-start;list-style:none;margin:0;padding:0;font-weight:600}
li:nth-child(1){color:var(--pass)}
li:nth-child(2){color:var(--fail)}
</style>
