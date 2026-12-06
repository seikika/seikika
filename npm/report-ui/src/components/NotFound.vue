<script setup lang="ts">
import { hrefTo } from "../lib/nav";
/** A link the report cannot read, with the two ways back in (`notFound`). */
defineProps<{ message: string }>();
</script>

<template>
  <section>
    <h2>Not found</h2>
    <p class="lede">{{ message + " The link may be from an older report." }}</p>
    <p><a :href="hrefTo('overview')">Go to the overview</a>{{ " · " }}<a :href="hrefTo('catalog')">Browse the catalog</a></p>
  </section>
</template>
