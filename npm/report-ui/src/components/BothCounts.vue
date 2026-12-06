<script setup lang="ts">
/** Both counting rules as a small table, the comparison's own rule marked (`bothCounts`). */
import { COUNTS, countWords } from "../lib/rings";

defineProps<{ v: { both?: Record<"strict" | "majority", Record<string, number>>; majority?: boolean | null; unknown: number }; n: number }>();
</script>

<template>
  <dl v-if="v.both && v.majority != null && !(n && v.unknown >= n)" class="both-counts">
    <div v-for="c in COUNTS" :key="c.key" :class="(c.key === 'majority') === !!v.majority ? 'mine' : ''" :title="'The ' + c.label.toLowerCase() + ': ' + c.def + '.'">
      <dt>{{ c.label }}<small v-if="(c.key === 'majority') === !!v.majority">{{ " · this comparison's verdict" }}</small></dt>
      <dd>{{ countWords(v.both[c.key], c.key) }}</dd>
    </div>
  </dl>
</template>
