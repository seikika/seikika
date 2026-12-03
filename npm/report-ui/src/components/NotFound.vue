<script setup lang="ts">
/** A link the report cannot read, with the two ways back in (`notFound`). */
defineProps<{ message: string }>();
</script>

<template>
  <section>
    <h2>Not found</h2>
    <p class="lede">{{ message + " The link may be from an older report." }}</p>
    <p><a href="#overview">Go to the overview</a>{{ " · " }}<a href="#catalog">Browse the catalog</a></p>
  </section>
</template>
