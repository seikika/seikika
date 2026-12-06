<script setup lang="ts">
/** A link to a rule under its title, its why on hover and in the description (`ruleLink`). `shown`: the why is already printed beside it. */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import { enc } from "../lib/href";
import { RULE_WHY, ruleTitle } from "../lib/rules";

const props = defineProps<{ card: string; rule: string; text?: string; shown?: boolean }>();
const why = computed(() => !props.shown && RULE_WHY.get(props.card + "\u0000" + props.rule));
</script>

<template>
  <a :href="hrefTo('rule/' + enc(card) + '/' + enc(rule))" class="rl" :data-tip="why ? 'Why: ' + why + (text ? '' : ' (' + rule + ')') : undefined"
    :aria-description="why ? 'Why: ' + why : undefined" :title="!why && !text ? rule : undefined">{{ text || ruleTitle(card, rule) }}</a>
</template>
