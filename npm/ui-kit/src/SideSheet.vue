<script setup lang="ts">
import { provide, useTemplateRef } from "vue";
import { DialogBackdrop, DialogCloseTrigger, DialogContent, DialogDescription, DialogPositioner, DialogRoot, DialogTitle } from "@ark-ui/vue/dialog";

// Keep floating controls in the dialog's focus scope, outside the scrolling body.
provide("seikika-sheet-overlays", useTemplateRef<HTMLDivElement>("overlays"));
const open = defineModel<boolean>("open", { default: false });
/**
 * A panel that slides in from the edge for secondary work: exploring, filtering, previewing.
 * It keeps the page's content in place behind it. Escape, the close button and the backdrop close it.
 * Built on the Ark UI dialog (Zag.js): focus is trapped while open and returned to the trigger on close.
 */
interface Props {
  /** Heading of the sheet. */
  title: string;
  /** One line under the title. */
  description?: string;
  /** Edge it enters from. */
  side?: "end" | "start";
  /** `wide` for tables and grids, `narrow` for navigation. */
  size?: "narrow" | "wide";
}
withDefaults(defineProps<Props>(), { side: "end", size: "wide" });
</script>

<template>
  <DialogRoot v-model:open="open" lazy-mount>
    <Teleport to="body">
      <DialogBackdrop class="seikika-ui sk-sheet-backdrop" />
      <DialogPositioner class="seikika-ui sk-sheet-positioner" :data-side="side">
        <DialogContent class="sk-sheet" :data-side="side" :data-size="size">
          <header class="sk-sheet-head">
            <div>
              <DialogTitle class="sk-sheet-title">{{ title }}</DialogTitle>
              <DialogDescription v-if="description" class="sk-sheet-description">{{ description }}</DialogDescription>
            </div>
            <DialogCloseTrigger class="sk-button sk-sheet-close" data-variant="ghost" data-size="sm" aria-label="Close">
              <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true" focusable="false"><path d="M3.5 3.5l9 9m0-9l-9 9" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
            </DialogCloseTrigger>
          </header>
          <div class="sk-sheet-body"><slot /></div>
          <div ref="overlays"></div>
        </DialogContent>
      </DialogPositioner>
    </Teleport>
  </DialogRoot>
</template>
