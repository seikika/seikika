<script setup lang="ts">
/** The next medal on a scorecard as a sentence: who needs which rule, or the lift to the next level. */
import NamedAt from "./NamedAt.vue";

defineProps<{
  step: {
    href: string; title: string; up: string; n: number; exact: boolean; named: string[] | null; entities: string; verb: string;
    rule: { href: string; text: string } | null;
  };
}>();
</script>

<template>
  <template v-if="step.named"><NamedAt :ids="step.named" />{{ " on " }}<a :href="step.href">{{ step.title }}</a>{{ step.verb }}<a v-if="step.rule" :href="step.rule.href">{{ step.rule.text }}</a>.</template>
  <template v-else-if="step.exact">{{ step.entities + " on " }}<a :href="step.href">{{ step.title }}</a>{{ step.verb }}<a v-if="step.rule" :href="step.rule.href">{{ step.rule.text }}</a>.</template>
  <template v-else>{{ "lift " + step.entities + " to " + step.up + " on " }}<a :href="step.href">{{ step.title }}</a><template v-if="step.rule">{{ ". " + step.n + (step.n === 1 ? " needs " : " need ") }}<a :href="step.rule.href">{{ step.rule.text }}</a>{{ " first." }}</template><template v-else>.</template></template>
</template>
