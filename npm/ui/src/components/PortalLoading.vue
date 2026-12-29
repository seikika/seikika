<script setup lang="ts">
/** The page that is on its way: its name at once, and the shape of what follows. */
defineProps<{ title: string }>();
</script>

<template>
  <div class="portal-loading" aria-busy="true">
    <h2>{{ title }}</h2>
    <p class="sr" role="status">Loading {{ title }}…</p>
    <div aria-hidden="true">
      <span v-for="width in [38, 62]" :key="width" :style="{ inlineSize: width + '%' }"></span>
      <div class="portal-loading-card"><span v-for="width in [30, 92, 84, 71]" :key="width" :style="{ inlineSize: width + '%' }"></span></div>
      <div class="portal-loading-card"><span v-for="width in [24, 78, 88]" :key="width" :style="{ inlineSize: width + '%' }"></span></div>
    </div>
  </div>
</template>

<style scoped>
.portal-loading h2 { overflow-wrap: anywhere; }
.portal-loading span { display: block; height: .8rem; max-width: 40rem; margin-block: .75rem; border-radius: 4px; background: var(--line); }
.portal-loading-card { margin-block-start: 1.25rem; padding: .5rem 1.25rem; border: 1px solid var(--line); border-radius: 10px; background: var(--card); }
/* A quick answer shows no shapes at all, so nothing flashes. */
.portal-loading > div { animation: portal-loading-in .2s .25s both; }
@media (prefers-reduced-motion: no-preference) {
  .portal-loading span { animation: portal-loading-pulse 1.6s ease-in-out infinite alternate; }
}
@keyframes portal-loading-in { from { opacity: 0; } }
@keyframes portal-loading-pulse { to { opacity: .45; } }
</style>
