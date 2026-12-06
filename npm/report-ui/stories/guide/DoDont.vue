<script setup lang="ts">
/** A pair of examples: what to do and what to avoid, each with its reason. */
defineProps<{ do: string; dont: string }>();
</script>

<template>
  <div class="sg-dodont">
    <figure class="sg-example" style="margin: 0">
      <div class="sg-example-stage"><slot name="do" /></div>
      <p class="sg-rule sg-do"><b>Do</b>{{ $props.do }}</p>
    </figure>
    <figure class="sg-example" style="margin: 0">
      <div class="sg-example-stage"><slot name="dont" /></div>
      <p class="sg-rule sg-dont"><b>Don't</b>{{ dont }}</p>
    </figure>
  </div>
</template>
