<script setup lang="ts">
/** Up to three entities, each a link; a decision record leads with what it is and its file follows in small type. */
import { hrefTo } from "../lib/nav";
import { entityLead } from "../lib/campaigns";
import { enc } from "../lib/href";

defineProps<{ ids: readonly string[] }>();
</script>

<template>
  <template v-for="(id, i) in ids" :key="id">{{ i ? (i === ids.length - 1 ? " and " : ", ") : "" }}<a :href="hrefTo('entity/' + enc(id))">{{ entityLead(id).label }}</a><small
    v-if="entityLead(id).file" class="sub">{{ " (" + entityLead(id).file + ")" }}</small></template>
</template>
