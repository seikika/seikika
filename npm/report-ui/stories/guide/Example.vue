<script setup lang="ts">
/** A live example on a stage, with an optional caption and the source a reader would copy. */
withDefaults(defineProps<{
  caption?: string;
  code?: string;
  surface?: "card" | "tint" | "ink" | "bg";
  layout?: "row" | "stack";
}>(), { surface: "card", layout: "row" });
</script>

<template>
  <figure class="sg-example" style="margin: 0">
    <div class="sg-example-stage" :data-surface="surface" :data-layout="layout"><slot /></div>
    <figcaption v-if="caption || $slots.caption" class="sg-example-caption"><slot name="caption">{{ caption }}</slot></figcaption>
    <pre v-if="code" class="sg-code"><code>{{ code }}</code></pre>
  </figure>
</template>
