<script setup lang="ts">
/**
 * Read the requirements by level and identify their published source.
 * @pageId scorecard.definition
 * @audience adopter
 * @task read-scorecard
 * @alternative scorecard - Results explain which records fall short.
 */
/**
 * Trace failed checks on the scorecard and decide what its author should change.
 * @pageId scorecard.quality
 * @audience author
 * @task assess-scorecard
 * @alternative overview.standards - The overview compares many definitions.
 */
/**
 * Understand a single requirement, its rationale and its decision procedure.
 * @pageId rule.definition
 * @audience adopter
 * @task read-rule
 * @alternative scorecard.definition - The parent groups requirements by level.
 */
/**
 * Check whether the rule itself has been evaluated and find gaps in its design.
 * @pageId rule.quality
 * @audience author
 * @task assess-rule
 * @alternative rule - Results explain failures on the records the rule tests.
 */
/** Navigation within one definition. Each link is a shareable URL, including in a static report. */
import { computed, inject } from "vue";
import type { CatalogReport } from "../types";
import type { Definition } from "../entity-page/definition";
import type { Query } from "../lib/routes";
import { origin, panels, panelRoute, selectedPanel, standardFilters, type Panel } from "../lib/standard-panel";
import { standardReviews } from "../lib/standard-review";
import { plural } from "../lib/words";
import { hrefTo } from "../lib/nav";
import { enc } from "../lib/href";
import { publication } from "../lib/federation-directory";
import { targetTitle } from "../lib/scorecard-target";
import StandardReview from "./StandardReview.vue";
import DefinitionAbout from "../entity-page/blocks/DefinitionAbout.vue";

const props = defineProps<{
  data: CatalogReport; id?: string; def: Definition; query?: Query; model?: boolean; directory?: boolean;
}>();
const filters = inject(standardFilters, undefined);
const active = computed(() => selectedPanel(props.query));
const source = computed(() => origin(props.data,props.def));
const item = computed(() => props.id ? standardReviews(props.data,props.id)[0] : undefined);
const path = computed(() => props.def.kind === "rule"
  ? "rule/"+enc(props.def.name)+"/"+enc(props.def.rule) : "scorecard/"+enc(props.def.name));
const href = (panel: Panel) => hrefTo(panelRoute(path.value, filters?.value ?? props.query ?? {},panel));
const target = computed(() => targetTitle(props.data, props.def.card));
const testGap = computed(() => {
  const fields = props.id && props.data.entities?.[props.id]?.fields;
  if (!fields || props.def.kind !== "scorecard" || !Array.isArray(fields.untestedRules)) return undefined;
  const open = new Set(fields.untestedRules);
  const rules = Object.keys(props.def.card.rules);
  if (!open.size || ![...open].every(key => rules.includes(key))) return undefined;
  return plural(open.size,"rule") + " without test expectations out of " + rules.length + ".";
});
const labels = { definition:"Definition", results:"Results", quality:"Quality" };
const hints = computed(() => {
  const d = props.def;
  const totals = item.value?.totals;
  const rows = Object.values(props.data.scores[d.name] ?? {}).filter(row => row.level !== "skipped");
  let results = plural(rows.length,"record");
  if (d.kind === "rule") {
    const checks = rows.map(row => row.rules?.[d.rule]).filter(o => o && o !== "skipped");
    const failures = checks.filter(o => o === "fail").length;
    results = failures ? failures + " failed" : plural(checks.length,"record");
  } else {
    const top = d.card.levels?.at(-1);
    const incomplete = props.data.unassessed?.[d.name]?.length || rows.some(row => Object.values(row.rules ?? {}).includes("unknown"));
    if (top && rows.length && !incomplete) results = rows.filter(row => row.level === top).length + "/" + rows.length + " " + top;
  }
  const quality = totals?.total ? plural(totals.fail,"failure") : "Unrated";
  return {
    definition: d.kind === "rule" ? d.card.rules[d.rule].level : plural(Object.keys(d.card.rules).length,"rule"),
    results,
    quality: totals?.total && !totals.fail ? totals.pass + "/" + totals.total + " passed" : quality,
  };
});
</script>

<template>
  <div class="standard-views">
    <nav aria-label="Standard views">
      <a v-for="key in panels" :key="key" :href="href(key)" :data-standard-tab="key"
        :aria-current="key === active ? 'page' : undefined">
        <strong>{{ labels[key] }}</strong><span>{{ hints[key] }}</span>
      </a>
    </nav>
    <section v-if="active === 'definition'" class="publisher">
      <h3>Where this {{ def.kind }} comes from</h3>
      <p>Source report · <a v-if="directory" :href="publication(source.key)">{{ source.publisher }}</a>
        <strong v-else>{{ source.publisher }}</strong> · <code>{{ source.name }}</code></p>
      <p v-if="source.standard">Shared standard · <strong>{{ source.standard.title }}</strong> · {{ source.standard.version }}</p>
      <p v-else>This report does not say whether the definition was written here or imported. A reference alone cannot establish its origin.</p>
    </section>
    <DefinitionAbout v-if="active === 'definition' && !model" :ctx="{data,query}" :def="def" />
    <section v-else-if="active === 'quality'" class="review">
      <h3>Quality of this {{ def.kind }}</h3>
      <p v-if="testGap">{{ testGap }}</p>
      <StandardReview v-if="item" :data="data" :item="item" :query="query ?? {}" inline />
      <p v-else>Unrated. No quality checks were published for this {{ def.kind }}.</p>
      <p v-if="!item?.totals.total">To evaluate it, publish checks against the {{ def.kind }} definition. Results for {{ target }} records cannot establish its quality.</p>
    </section>
    <p v-else-if="active === 'results'" class="subject">Results for <strong>{{ target }}</strong> records under this {{ def.kind }}.</p>
  </div>
</template>

<style scoped>
.standard-views { margin-block:14px; min-width:0; color:var(--fg); overflow-wrap:anywhere; font-size:1rem; line-height:1.5; }
nav { display:grid; grid-template-columns:repeat(3,minmax(0,1fr)); gap:4px; border-bottom:1px solid var(--color-line); }
nav a { display:flex; flex-direction:column; align-items:center; justify-content:center; text-align:center; border-radius:8px 8px 0 0; padding:10px 2px 9px; color:inherit; text-decoration:none; border-bottom:3px solid transparent; }
nav a:hover, nav a:focus-visible { background:var(--color-tint); text-decoration:underline; }
nav a[aria-current] { background:var(--color-tint); border-bottom-color:currentColor; }
nav strong { font-size:15px; font-weight:650; }
nav span { font-size:13px; font-variant-numeric:tabular-nums; }
.publisher,.review { margin-block:16px; max-width:76ch; }
.publisher { padding-inline-start:14px; border-inline-start:3px solid var(--color-line); }
.standard-views h3 { text-transform:none; font-size:1.1rem; letter-spacing:normal; color:inherit; margin:0; }
.standard-views p { margin:6px 0; }
.subject { padding-top:5px; }
@media (max-width:480px) { nav { gap:0; } nav strong { font-size:14px; } nav span { font-size:12px; } }
</style>
