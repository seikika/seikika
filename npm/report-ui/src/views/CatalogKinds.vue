<script setup lang="ts">
/** Every kind in the catalog, by group: what each is, how many entities it has and their weakest levels. */
import { computed } from "vue";
import LevelBar from "../components/LevelBar.vue";
import RichText from "../components/RichText.vue";
import { kindParts } from "../lib/bars";
import { enc } from "../lib/href";
import { kindDescription, kindGroupsOf, kindTitle, scorecardSplit } from "../lib/kinds";
import { fill, ownLevel } from "../lib/levels";
import type { Summary } from "../lib/summary";
import { firstSentence, fmt, plural, unscoredSentence } from "../lib/words";
import type { CatalogReport } from "../types";

const props = defineProps<{ data: CatalogReport; summary: Summary; scored: Record<string, boolean>; compared: Record<string, boolean> }>();
const D = computed(() => props.data);
const groups = computed(() => kindGroupsOf(D.value));
const kindTotal = computed(() => groups.value.reduce((n, g) => n + g.kinds.length, 0));
const states = computed(() => [...props.summary.worstState.values()]);
const LEGEND = ["none", "bronze", "silver", "gold", "unscored"];

function tile(k: string) {
  const ids = D.value.catalog[k];
  const scored = props.scored[k];
  const unscored = scored ? ids.filter(id => !props.summary.worst[id]).length : 0;
  const description = kindDescription(D.value, k);
  const parts = scored ? kindParts(props.summary, ids) : [];
  const byLevel: Record<string, number> = {};
  for (const p of parts) if (p.level !== "unscored") byLevel[p.level] = (byLevel[p.level] || 0) + p.n;
  return {
    k, description, parts, scored,
    count: plural(ids.length, "entity", "entities") + scorecardSplit(D.value, k) + (scored ? (unscored ? " · " + fmt(unscored) + " not scored" : "") : props.compared[k] ? " · compared" : " · not scored"),
    why: unscored * 10 > ids.length ? unscoredSentence(description) : null,
    mix: Object.keys(byLevel).map(l => fmt(byLevel[l]) + " " + ownLevel(D.value, k, l)),
  };
}
const groupSub = (g: { count?: number; kinds: string[] }) => plural(g.count, "entity", "entities")
  + (g.kinds.length > 1 ? ": " + g.kinds.map(k => fmt(((D.value.catalog || {})[k] || []).length) + " " + kindTitle(D.value, k)).join(" · ") : "");
</script>

<template>
  <section>
    <div class="head"><h2>Catalog</h2><span class="sub">{{ fmt(summary.entityCount) + " entities in " + kindTotal + " kinds and " + plural(groups.length, "group") }}</span></div>
    <p class="lede">{{ data.publicCatalog ? "Browse the repositories published by this portal." : data.sources ? "Browse entities from the local portal and federated repositories by kind." : "Everything the portal derived from this repository, grouped by what it is about. The bar under a kind shows each entity's lowest level across the scorecards that rate it; pick a kind to list its entities." }}</p>
    <div v-if="!data.publicCatalog" class="legend" style="margin:0 0 12px">
      <span v-for="l in LEGEND" :key="l"><span v-if="l === 'unscored'" class="dot unscored"></span><span v-else class="dot" :style="'background:' + fill(l)"></span>{{ l === "unscored" ? "not scored: out of every scorecard's scope, or none has run on it" : l }}</span>
      <span v-if="states.includes('hollow')"><span class="dot hatch" :style="'--seg:' + fill('bronze')"></span>hatched: not assessed by an agent yet</span>
      <span v-if="states.includes('unrun')"><span class="dot dots" :style="'--seg:' + fill('silver')"></span>◌ dotted: provisional, checks not run in this build</span>
    </div>
    <div>
      <div v-for="g in groups" :key="g.name" class="kgroup">
        <div class="kgh"><h3>{{ g.title }}</h3><span class="sub">{{ groupSub(g) }}</span></div>
        <p v-if="g.description" class="sub kgd">{{ g.description }}</p>
        <div class="kinds">
          <a v-for="t in g.kinds.map(tile)" :key="t.k" :href="'#catalog/' + enc(t.k)" class="kind" :title="t.description ? t.description.replace(/`/g, '') : undefined">
            <strong>{{ kindTitle(data, t.k) }}</strong>
            <small v-if="t.description"><RichText :text="firstSentence(t.description)" /></small>
            <span>{{ t.count }}</span>
            <small v-if="t.why" class="kwhy"><RichText :text="t.why" /></small>
            <template v-if="t.scored">
              <LevelBar v-if="t.parts.length" :parts="t.parts" cls="xs" />
              <small v-if="t.mix.length" class="kmix" title="Each entity counted at its weakest level">{{ t.mix.join(" · ") }}</small>
            </template>
          </a>
        </div>
      </div>
    </div>
  </section>
</template>
