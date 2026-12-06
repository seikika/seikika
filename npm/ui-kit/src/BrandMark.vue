<script setup lang="ts">
/**
 * The Seikika calibration mark: three bands and a vermilion checkpoint.
 * Inline SVG, so the offline report and any host page show it without a file path.
 * `tone="ink"` draws it for an ink panel. Operators rebrand by replacing the slot.
 */
interface Props {
  /** Rendered size in CSS pixels. */
  size?: number;
  /** `paper` for light surfaces, `ink` for the brand bar, `mono` for one-color reproduction. */
  tone?: "paper" | "ink" | "mono";
  /** Accessible name. Omit when a visible wordmark sits beside the mark. */
  label?: string;
}
withDefaults(defineProps<Props>(), { size: 28, tone: "paper" });
</script>

<template>
  <span class="sk-brand-mark" :data-tone="tone">
    <slot>
      <svg :width="size" :height="size" viewBox="0 0 40 40" :role="label ? 'img' : undefined"
        :aria-label="label" :aria-hidden="label ? undefined : 'true'" focusable="false">
        <path class="sk-brand-mark-bands" d="M4 6h32v7H4zm0 11h21v7H4zm0 11h32v7H4z" />
        <path class="sk-brand-mark-check" d="M29 17h7v7h-7z" />
      </svg>
    </slot>
  </span>
</template>
