<script setup lang="ts">
/**
 * How groups compare: owners, sources or kinds ranked by the weakest level of their entities.
 * An owner sees where their area stands beside the others; an executive sees where risk concentrates.
 */
import { computed, ref, watch } from "vue";
import type { CatalogReport } from "./types";
import type { Summary } from "./lib/summary";
import { DIMENSION_LABEL, standingDimensions, standings, type StandingDimension } from "./lib/standings";

const props = defineProps<{ data: CatalogReport; summary: Summary }>();
const dimensions = computed(() => standingDimensions(props.data, props.summary));
const dimension = ref<StandingDimension>("kind");
watch(dimensions, list => { if (!list.includes(dimension.value) && list[0]) dimension.value = list[0]; }, { immediate: true });
const rows = computed(() => dimensions.value.length ? standings(props.data, props.summary, dimension.value) : []);
const order = ref<"weakest" | "strongest">("weakest");
const sorted = computed(() => order.value === "weakest" ? rows.value : [...rows.value].reverse());
const FOLD = 8;
const expanded = ref(false);
const shown = computed(() => expanded.value ? sorted.value : sorted.value.slice(0, FOLD));
const levels = ["none", "bronze", "silver", "gold"] as const;
const lead = computed(() => {
  if (rows.value.length < 2) return "";
  const weakest = rows.value.reduce((a, b) => b.noneShare > a.noneShare ? b : a);
  const leader = rows.value.reduce((a, b) => b.topShare > a.topShare ? b : a);
  const noun = DIMENSION_LABEL[dimension.value].toLowerCase();
  const parts = [
    weakest.noneShare > 0 ? `${weakest.label} has the largest share at none (${weakest.noneShare}%).` : `No ${noun} has entities at none.`,
    leader.topShare > 0 ? `${leader.label} leads with ${leader.topShare}% at the top level.` : "",
    `Each ${noun}'s bar shows its entities by their weakest level.`,
  ];
  return parts.filter(Boolean).join(" ");
});
</script>

<template>
  <section v-if="dimensions.length" class="standings" aria-labelledby="standings-heading">
    <div class="head">
      <h2 id="standings-heading">How groups compare</h2>
      <div class="standings-controls">
        <div v-if="dimensions.length > 1" class="sk-segmented" role="group" aria-label="Compare by">
          <button v-for="d in dimensions" :key="d" type="button" :aria-pressed="dimension === d" @click="dimension = d; expanded = false">{{ DIMENSION_LABEL[d] }}</button>
        </div>
        <div class="sk-segmented" role="group" aria-label="Order">
          <button type="button" :aria-pressed="order === 'weakest'" @click="order = 'weakest'">Weakest first</button>
          <button type="button" :aria-pressed="order === 'strongest'" @click="order = 'strongest'">Strongest first</button>
        </div>
      </div>
    </div>
    <p v-if="lead" class="lede">{{ lead }}</p>
    <div class="standings-scroll" role="region" :aria-label="'Standing by ' + DIMENSION_LABEL[dimension].toLowerCase()" tabindex="0">
      <table class="standings-table">
        <caption class="sk-sr">Entities by weakest level, per {{ DIMENSION_LABEL[dimension].toLowerCase() }}, {{ order }} first</caption>
        <thead>
          <tr>
            <th scope="col">{{ DIMENSION_LABEL[dimension] }}</th>
            <th scope="col" class="n">Entities</th>
            <th scope="col" class="dist">Weakest level</th>
            <th scope="col" class="n">At top level</th>
            <th scope="col" class="n">At none</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="row in shown" :key="row.key">
            <th scope="row"><a v-if="row.href" :href="row.href">{{ row.label }}</a><template v-else>{{ row.label }}</template></th>
            <td class="n">{{ row.entities.toLocaleString() }}</td>
            <td class="dist">
              <span class="standings-bar" role="img"
                :aria-label="levels.map(l => row.levels[l] + ' ' + l).join(', ')">
                <span v-for="l in levels" v-show="row.levels[l]" :key="l" :data-level="l" :style="{ flexGrow: row.levels[l] }" />
              </span>
            </td>
            <td class="n">{{ row.topShare }}%</td>
            <td class="n" :class="{ bad: row.levels.none }">{{ row.levels.none.toLocaleString() }}</td>
          </tr>
        </tbody>
      </table>
    </div>
    <button v-if="rows.length > FOLD" type="button" class="link" :aria-expanded="expanded" @click="expanded = !expanded">
      {{ expanded ? 'Show the first ' + FOLD : 'Show all ' + rows.length }}
    </button>
  </section>
</template>
