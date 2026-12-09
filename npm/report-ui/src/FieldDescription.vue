<script setup lang="ts">
import { ref, useId } from "vue";
import Tooltip from "@seikika/ui/components/Tooltip.vue";

defineProps<{ label: string; text: string }>();
const id = useId();
const open = ref(false);
</script>

<template>
  <span class="field-help" @keydown.esc.stop="open = false" @focusout="open = false">
    <Tooltip :text="text" :disabled="open">
      <button type="button" class="field-help-trigger" :aria-label="'Describe ' + label" :aria-controls="id"
        :aria-expanded="open" @click="open = !open">
        <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor"
          stroke-width="1.2" stroke-linecap="round" aria-hidden="true" focusable="false">
          <circle cx="8" cy="8" r="6.25" /><path d="M8 7.6v3.3m0-5.8v.1" />
        </svg>
      </button>
    </Tooltip>
    <span v-show="open" :id="id" class="field-help-text">{{ text }}</span>
  </span>
</template>

<style scoped>
.field-help { display:inline-block; vertical-align:middle; }
.field-help-trigger {
  display:inline-grid; place-items:center; padding:0; min-width:24px; min-height:24px;
  border:0; border-radius:var(--radius-sm); background:transparent; color:var(--color-muted); cursor:pointer;
}
.field-help-trigger:hover, .field-help-trigger[aria-expanded="true"] { background:var(--color-tint); color:var(--color-fg); }
.field-help-text {
  position:absolute; z-index:var(--z-popover); inset-block-start:100%; inset-inline-start:0;
  width:min(14rem,70vw); padding:6px 8px; border:1px solid var(--color-line); border-radius:var(--radius-md);
  background:var(--color-card); color:var(--color-fg); box-shadow:var(--shadow-2);
  font:var(--font-size-sm) / 1.4 var(--font-family-body);
}
@media (pointer:coarse) {
  .field-help-trigger { min-width:44px; min-height:44px; }
}
</style>
