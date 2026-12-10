<script setup lang="ts">
import { computed } from "vue";
import { safeColor } from "./share-bar";

/**
 * A short label for a state or a category. The word carries the meaning; tone only reinforces it.
 * Use `count` for a number beside a navigation item, and `swatch` for a category that has a colour
 * of its own, such as a language.
 */
interface Props {
  /** Semantic tone. `brand` is for product moments only, never for a status. */
  tone?: "neutral" | "accent" | "success" | "danger" | "warning" | "judged" | "brand";
  /** `soft` fills, `outline` draws a border only, `count` is a compact pill for numbers. */
  variant?: "soft" | "outline" | "count";
  /** A dot in the category's own colour before the label, as `#RGB` or `#RRGGBB`; any other value draws none. */
  swatch?: string | null;
}
const props = withDefaults(defineProps<Props>(), { tone: "neutral", variant: "soft", swatch: undefined });
const dot = computed(() => safeColor(props.swatch));
</script>

<template>
  <span class="sk-badge" :data-tone="tone" :data-variant="variant"><i v-if="dot" class="sk-swatch" :style="{ background: dot }" aria-hidden="true"></i><slot /></span>
</template>
