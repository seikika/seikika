<script setup lang="ts">
/**
 * A block that interrupts reading on purpose: a note, a warning, a failure or a success.
 * Keep it to one decision. Errors a reader can fix inside a form are field errors, not callouts.
 */
interface Props {
  /** Semantic tone. */
  tone?: "info" | "success" | "warning" | "danger" | "judged";
  /** Optional bold first line. */
  title?: string;
  /** Use `status` for a live update and `alert` only for an error that needs attention now. */
  role?: "note" | "status" | "alert";
}
withDefaults(defineProps<Props>(), { tone: "info", role: "note" });
</script>

<template>
  <div class="sk-callout" :data-tone="tone" :role="role">
    <p v-if="title" class="sk-callout-title">{{ title }}</p>
    <div class="sk-callout-body"><slot /></div>
  </div>
</template>
