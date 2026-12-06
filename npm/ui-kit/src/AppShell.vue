<script setup lang="ts">
/**
 * The desktop-first frame for the portal and the report: an ink brand bar, a navigation rail and the page.
 * At 1100px and above the rail sits beside the page and stays in view while it scrolls.
 * Below that, the rail's content stacks above the page; hosts usually move it into a SideSheet.
 */
interface Props {
  /** Accessible name of the navigation rail. */
  navLabel?: string;
}
defineProps<Props>();
</script>

<template>
  <div class="sk-shell" :data-has-nav="$slots.nav ? 'true' : undefined">
    <div v-if="$slots.bar" class="sk-shell-bar"><div class="sk-shell-bar-inner"><slot name="bar" /></div></div>
    <div class="sk-shell-body">
      <nav v-if="$slots.nav" class="sk-shell-nav" :aria-label="navLabel ?? 'Sections'"><slot name="nav" /></nav>
      <div class="sk-shell-main"><slot /></div>
    </div>
  </div>
</template>
