<script setup lang="ts">
/**
 * Identify one record’s owner, evidence, checks and available actions.
 * @pageId entity
 * @entry
 * @audience owner
 * @task inspect-record
 * @alternative overview.guide - The guide helps locate records by topic.
 */
/** One entity across every scorecard that rates it: breadcrumb, heading with each scorecard's level, then its results. */
import { computed } from "vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import { modelPart, roleForEntity } from "@seikika/ui/standard-role";
import { kindTitle } from "../lib/kinds";
import { shortId } from "../lib/rings";
import type { Route } from "../lib/routes";
import type { Summary } from "../lib/summary";
import { plural } from "../lib/words";
import type { CatalogReport } from "../types";
import EntityCrumbs from "./EntityCrumbs.vue";
import EntityLevelChips from "./EntityLevelChips.vue";
import EntityScores from "./EntityScores.vue";

const props = defineProps<{ data: CatalogReport; summary: Summary; route: Route }>();
const id = computed(() => props.route.id as string);
const kind = computed<string | undefined>(() => props.summary.kindOf[id.value]);
const short = computed(() => shortId(id.value));
const cards = computed(() => Object.keys(props.data.scorecards || {}).filter(name => props.data.scores[name] && props.data.scores[name][id.value]).length);
const role = computed(() => ["scorecard", "rule"].includes(modelPart(kind.value, props.data.kinds) ?? "") ? roleForEntity(props.data, id.value) : null);
</script>

<template>
  <section :key="id">
    <EntityCrumbs :data="data" :summary="summary" :id="id" />
    <div class="ehead">
      <div>
        <h2>{{ short }}</h2>
        <code v-if="short !== id">{{ id }}</code>
        <div class="sub"><RoleMark v-if="role" :role="role" />{{ (role ? " " : "") + (kind ? kindTitle(data, kind) : "unknown kind") + " · " + plural(cards, "scorecard") }}</div>
        <p v-if="role === 'meta'">This is a meta-standard. Gold means it is well-formed, not that the work has passed.</p>
        <p v-else-if="role === 'standard'">This is a standard. Its own medal, below, is a meta-standard result about this standard.</p>
        <EntityLevelChips :data="data" :summary="summary" :id="id" />
      </div>
    </div>
    <EntityScores :data="data" :summary="summary" :id="id" />
  </section>
</template>
