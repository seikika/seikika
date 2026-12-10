<script setup lang="ts">
/**
 * One entity as a card: its name and summary, a level for each scorecard that rates its kind, and the
 * facts the kind features. A level that may not hold is drawn hollow, as everywhere.
 */
import { safeColor } from "@seikika/ui/share-bar";
import LevelPill from "../components/LevelPill.vue";
import { entityNamer } from "../lib/entity-relations";
import { factText, fieldValue, type ShownField } from "../lib/kind-display";
import type { CatalogReport } from "../types";
import type { KindRow } from "./catalog-types";

const props = defineProps<{ data: CatalogReport; row: KindRow; facts: ShownField[] }>();
const name = (id: string) => entityNamer(props.data)(id);
// An entity with a colour of its own, such as a language's from Linguist, shows it beside its name.
</script>

<template>
  <article class="card kind-card">
    <h3><i v-if="safeColor(row.fields.color)" class="sk-swatch kind-card-swatch" :style="{ background: safeColor(row.fields.color) }" aria-hidden="true"></i><a :href="row.href">{{ row.name }}</a></h3>
    <code v-if="row.name !== row.id" class="kind-card-id">{{ row.id }}</code>
    <p v-if="row.source" class="sub kind-card-source">{{ row.source }}</p>
    <p v-if="row.summary" class="kind-card-summary">{{ row.summary }}</p>
    <ul v-if="row.cells.some(c => c.level)" class="kind-card-levels" aria-label="Levels">
      <li v-for="c in row.cells.filter(cell => cell.level)" :key="c.name"><span class="kind-card-sc">{{ c.sc }}</span>
        <LevelPill :level="c.level!" :unassessed="c.unassessed" :unrun="c.unrun" :quiet="true" /></li>
    </ul>
    <dl v-if="facts.length" class="kind-card-facts">
      <div v-for="fact in facts" :key="fact.field" :title="fact.description">
        <dt>{{ fact.label }}</dt><dd>{{ factText(fact, fieldValue(row.fields, fact.field), name) }}</dd>
      </div>
    </dl>
  </article>
</template>
