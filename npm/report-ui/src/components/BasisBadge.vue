<script setup lang="ts">
/**
 * Tool-checked or agent-judged (`basisBadge`). A full badge and a `tip` are focus stops that open their
 * meaning; a `mini` badge sits inside links and dense rows and joins the row's accessible name;
 * `inControl` sits inside a form control.
 */
import { BASIS } from "../lib/basis";
import BasisIcon from "./BasisIcon.vue";

defineProps<{ basis: "measured" | "judged"; mini?: boolean | "tip"; inControl?: boolean; title?: string }>();
</script>

<template>
  <span v-if="mini === 'tip'" :class="'basis tip ' + basis + ' mini'" tabindex="0" :data-tip="BASIS[basis].label + ': ' + BASIS[basis].desc" :title="title"><BasisIcon :basis="basis" /><span class="bl">{{ BASIS[basis].label }}</span><span class="sr">{{ ": " + BASIS[basis].desc }}</span></span>
  <span v-else-if="mini" :class="'basis ' + basis + ' mini'" :data-tip="BASIS[basis].label + ': ' + BASIS[basis].desc" :title="title"><BasisIcon :basis="basis" /><span><span class="sr">{{ " (" }}</span><span class="bl">{{ BASIS[basis].label }}</span><span class="sr">)</span></span></span>
  <span v-else-if="inControl" :class="'basis ctl ' + basis" :data-tip="BASIS[basis].label + ': ' + BASIS[basis].desc" :title="title"><BasisIcon :basis="basis" /><span class="sr">{{ " (" }}</span><span class="bl">{{ BASIS[basis].label }}</span><span class="sr">)</span></span>
  <span v-else :class="'basis tip ' + basis" tabindex="0" :data-tip="BASIS[basis].desc" :title="title"><BasisIcon :basis="basis" />{{ BASIS[basis].label }}<span class="sr">{{ ": " + BASIS[basis].desc }}</span></span>
</template>
