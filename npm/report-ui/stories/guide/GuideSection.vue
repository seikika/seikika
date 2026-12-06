<script setup lang="ts">
defineProps<{ id: string; title: string; intro?: string }>();
</script>

<template>
  <section :id="id" class="sg-section" :aria-labelledby="id + '-h'">
    <h2 :id="id + '-h'">{{ title }}</h2>
    <p v-if="intro" class="sg-intro">{{ intro }}</p>
    <slot />
  </section>
</template>
