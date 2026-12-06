<script setup lang="ts">
/**
 * A button or a link styled as one. `primary` is ink on paper, the one main action in a region.
 * `secondary` is outlined, `ghost` is for toolbars, `quiet` for inline actions inside text.
 */
interface Props {
  /** Visual weight. */
  variant?: "primary" | "secondary" | "ghost" | "quiet";
  /** `sm` is for dense toolbars and table headers; targets stay at least 24px. */
  size?: "sm" | "md";
  /** Renders an anchor when set. */
  href?: string;
  /** Native button type. */
  type?: "button" | "submit" | "reset";
  /** Shown and not actionable. */
  disabled?: boolean;
}
withDefaults(defineProps<Props>(), { variant: "secondary", size: "md", type: "button" });
</script>

<template>
  <a v-if="href && !disabled" class="sk-button" :data-variant="variant" :data-size="size" :href="href"><slot /></a>
  <button v-else class="sk-button" :data-variant="variant" :data-size="size" :type="type" :disabled="disabled"><slot /></button>
</template>
