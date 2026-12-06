<script setup lang="ts">
/**
 * One number a reader should remember, with its label and what it counts.
 * Put a ring, a bar or a medal in the `visual` slot. Tone colors only the value.
 */
interface Props {
  /** What the number is, in a few words. */
  label: string;
  /** The number or short value, already formatted. */
  value: string | number;
  /** One sentence: what was counted and against what. */
  detail?: string;
  /** Tone of the value. */
  tone?: "neutral" | "success" | "danger" | "warning";
  /** Makes the whole tile a link to its detail. */
  href?: string;
}
withDefaults(defineProps<Props>(), { tone: "neutral" });
</script>

<template>
  <component :is="href ? 'a' : 'div'" class="sk-stat" :href="href" :data-tone="tone">
    <span v-if="$slots.visual" class="sk-stat-visual"><slot name="visual" /></span>
    <span class="sk-stat-text">
      <span class="sk-stat-label">{{ label }}</span>
      <span class="sk-stat-value">{{ value }}</span>
      <span v-if="detail" class="sk-stat-detail">{{ detail }}</span>
    </span>
  </component>
</template>
