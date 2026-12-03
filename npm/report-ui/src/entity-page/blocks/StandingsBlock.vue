<script setup lang="ts">
/**
 * Every scorecard that rates the entity, with its level and rules. In a federated view, the level
 * is the primary source's; where more than one source measured it, a line says whether they agree
 * (views[id].results).
 */
import { computed } from "vue";
import { title } from "../../lib/rings";
import EntityScores from "../../views/EntityScores.vue";
import type { BlockContext } from "../types";

const props = defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
const measured = computed(() => Object.entries(props.ctx.data.views?.[props.ctx.id]?.results ?? {})
  .filter(([card, r]) => props.ctx.data.scorecards[card] && r.sources.length > 1)
  .map(([card, r]) => ({ card, title: title(props.ctx.data, card), ...r })));
const agreeing = computed(() => measured.value.filter(r => r.agreement));
const disagreeing = computed(() => measured.value.filter(r => !r.agreement));
</script>

<template>
  <EntityScores :data="ctx.data" :summary="ctx.summary" :id="ctx.id" />
  <div v-if="measured.length" class="entity-agreement">
    <p v-if="agreeing.length">
      <template v-if="!disagreeing.length">Every source that measures it gives the same level.</template>
      <template v-else>Sources agree on {{ agreeing.map(r => r.title).join(", ") }}.</template>
    </p>
    <p v-for="r in disagreeing" :key="r.card" class="disagree">
      <b>{{ r.title }}:</b> sources disagree.
      <template v-for="(s, i) in r.sources" :key="s.portal"><template v-if="i">; </template>{{ s.portal }} says {{ s.level }}</template>.
    </p>
  </div>
</template>
