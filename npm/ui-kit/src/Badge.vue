<script setup lang="ts">
/**
 * A short label for a state or a category. The word carries the meaning; tone only reinforces it.
 * Use `count` for a number beside a navigation item.
 */
interface Props {
  /** Semantic tone. `brand` is for product moments only, never for a status. */
  tone?: "neutral" | "accent" | "success" | "danger" | "warning" | "judged" | "brand";
  /** `soft` fills, `outline` draws a border only, `count` is a compact pill for numbers. */
  variant?: "soft" | "outline" | "count";
}
withDefaults(defineProps<Props>(), { tone: "neutral", variant: "soft" });
</script>

<template>
  <span class="sk-badge" :data-tone="tone" :data-variant="variant"><slot /></span>
</template>
