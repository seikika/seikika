<script setup lang="ts">
/** Why a rule or a scorecard exists: its rationale and its links (`whyEl`). */
import RefLinks from "./RefLinks.vue";
import RichText from "./RichText.vue";

defineProps<{ def: { rationale?: string; links?: readonly { url?: string; title?: string }[] } | null | undefined; label?: string }>();
</script>

<template>
  <div v-if="def && (def.rationale || (def.links || []).length)" class="why"><b v-if="def.rationale">{{ label || "Why: " }}</b><RichText v-if="def.rationale" :text="def.rationale" /><RefLinks :links="def.links" /></div>
</template>
