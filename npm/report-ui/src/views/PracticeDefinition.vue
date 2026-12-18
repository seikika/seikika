<script setup lang="ts">
import { computed } from "vue";
import type { CatalogReport } from "../types";
import type { Query } from "../lib/routes";
import { kindTitle } from "../lib/kind-title";
import { compare, entityPath, labels, link, paginate, publication, type Directory } from "../lib/federation-directory";
import StandardViews from "./StandardViews.vue";
import { selectedPanel } from "../lib/standard-panel";
import type { Definition } from "../entity-page/definition";
import DirectoryPager from "./DirectoryPager.vue";
import RuleEvidence from "./RuleEvidence.vue";

const props = defineProps<{data: CatalogReport; index: Directory; card: string; rule?: string; query: Query}>();
const policy = computed(() => props.data.publishedCards?.[props.card]);
// Directory publications can omit the Scorecard and Rule catalog records.
// The directory only hosts work checks, so there is no meta-review to infer.
const definition = computed<Definition | undefined>(() => {
  const card = props.data.scorecards[props.card];
  if (!card) return undefined;
  return props.rule ? {kind:"rule",name:props.card,card,rule:props.rule} : {kind:"scorecard",name:props.card,card};
});
const panel = computed(() => definition.value ? selectedPanel(props.query) : "results");
const path = computed(() => props.rule ? "rule/"+encodeURIComponent(props.card)+"/"+encodeURIComponent(props.rule) : "scorecard/"+encodeURIComponent(props.card));
const pager = computed(() => paginate((props.index.cards.get(props.card) ?? []).filter(f => !props.rule || f.group.key === props.rule),props.query.page));
const change = (params:Record<string,string>) => link(path.value,params);
const source = computed(() => props.data.itemSources?.[props.card] ?? "local");
const rules = computed(() => Object.entries(policy.value?.definition.rules ?? {}).filter(([k]) => !props.rule || k === props.rule));
</script>

<template>
  <div v-if="policy && rules.length">
    <p class="fd-overline"><a :href="link('scorecards')">Published checks</a> / {{ kindTitle(data,policy.definition.kind) }}</p>
    <h2>{{ policy.definition.title || policy.name }}<template v-if="rule"> / {{ policy.definition.rules[rule]?.title || rule }}</template></h2>
    <StandardViews v-if="definition" :data="data" :def="definition" :query="query" directory />
    <template v-if="panel === 'results'">
    <p class="fd-lead">{{ policy.definition.description }}</p>
    <p>Source report · <a :href="publication(source)">{{ data.sources?.[source]?.title || source }}</a></p>
    <p class="fd-small">Observer identity is unverified. A report name does not establish endorsement.</p>
    <div v-for="[key,ruleDef] in rules" :key="key" class="fd-panel">
      <h3>{{ ruleDef.title || "What this rule measures" }}</h3>
      <p>{{ ruleDef.rationale || policy.definition.rationale }}</p>
      <p v-if="policy.definition.appliesTo">Applies when <code>{{ policy.definition.appliesTo }}</code></p>
      <p>{{ ruleDef.basis === 'judged' ? 'Judged' : 'Measured' }} against <code>{{ ruleDef.check }}</code></p>
      <p v-if="ruleDef.fix"><strong>If this fails</strong> · {{ ruleDef.fix }}</p>
      <a v-if="!rule && rules.length > 1" :href="link('rule/'+encodeURIComponent(card)+'/'+encodeURIComponent(key))">Rule details →</a>
    </div>
    <h3>Published results</h3>
    <p v-if="!pager.rows.length">No results were published for this check.</p>
    <article v-for="{group,item} in pager.rows" :key="JSON.stringify([item.id,group.key])" class="fd-result">
      <div class="fd-between">
        <strong><a :href="link(entityPath(item.id))">{{ item.label }}</a></strong>
        <span><i :data-state="item.state" />{{ labels[item.state] }}</span>
      </div>
      <p v-if="rules.length > 1">{{ group.title }}</p>
      <a v-if="group.items.length > 1" :href="compare(group,{entity:item.id})">Compare {{ group.items.length }} {{ kindTitle(data,group.kind).toLowerCase() }} results →</a>
      <details :open="pager.rows.length === 1"><summary>What supports this result?</summary>
        <RuleEvidence :group="group" :item="item" />
      </details>
    </article>
    <DirectoryPager :pager="pager" :change="change" />
    </template>
  </div>
  <h2 v-else>This definition is unavailable in this snapshot.</h2>
</template>
