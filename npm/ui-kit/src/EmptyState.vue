<script setup lang="ts">
/** Says why a list is empty and the one next step. Not an error: use a Callout for failures. */
interface Props {
  /** What is missing, in a short phrase. */
  title: string;
}
defineProps<Props>();
</script>

<template>
  <div class="sk-empty" role="status">
    <svg class="sk-empty-art" width="40" height="40" viewBox="0 0 40 40" aria-hidden="true" focusable="false">
      <path d="M4 6h32v7H4zm0 11h21v7H4zm0 11h32v7H4z" />
      <path class="sk-empty-check" d="M29 17h7v7h-7z" />
    </svg>
    <p class="sk-empty-title">{{ title }}</p>
    <div class="sk-empty-body"><slot /></div>
  </div>
</template>
