<script setup lang="ts">
/**
 * What to do next on every scorecard, as the core decided it (views[id].next): the rules between
 * the entity and its next level with their fix text, or the checks to run before its level holds.
 * Each names the scorecard's owner, who sets the bar: in a federated view, often another team.
 */
import { computed } from "vue";
import { principalLabel } from "@seikika/ui/entity";
import LevelBadge from "../../components/LevelBadge.vue";
import { enc } from "../../lib/href";
import { hrefTo } from "../../lib/nav";
import { title } from "../../lib/rings";
import { ruleTitle } from "../../lib/rules";
import type { BlockContext } from "../types";

const props = defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
const steps = computed(() => Object.entries(props.ctx.data.views?.[props.ctx.id]?.next ?? {})
  .filter(([card, n]) => props.ctx.data.scorecards[card] && (n.state === "blocked" || n.state === "unrun"))
  .map(([card, n]) => ({
    card, state: n.state, level: n.level, owner: props.ctx.data.scorecards[card].owner,
    rules: (n.rules ?? []).map(rule => ({
      rule, title: ruleTitle(card, rule), href: hrefTo("rule/" + enc(card) + "/" + enc(rule)),
      fix: props.ctx.data.scorecards[card].rules?.[rule]?.fix,
    })),
  }))
  // Checks to run come first: until they run, the level shown may not hold.
  .sort((a, b) => Number(b.state === "unrun") - Number(a.state === "unrun") || a.rules.length - b.rules.length));
</script>

<template>
  <ol class="next-steps">
    <li v-for="s in steps" :key="s.card">
      <p v-if="s.state === 'unrun'"><b>{{ title(ctx.data, s.card) }}:</b> run {{ s.rules.map(r => r.title).join(", ") }} and report again. Its level isn't established until they run.</p>
      <p v-else><b>{{ title(ctx.data, s.card) }}</b> · <LevelBadge :level="s.level!" /> needs<template v-if="s.owner"> (bar set by <span :title="s.owner">{{ principalLabel(s.owner) }}</span>)</template>:</p>
      <ul v-if="s.state === 'blocked'">
        <li v-for="r in s.rules" :key="r.rule"><a :href="r.href">{{ r.title }}</a><template v-if="r.fix">: {{ r.fix }}</template></li>
      </ul>
    </li>
  </ol>
</template>
