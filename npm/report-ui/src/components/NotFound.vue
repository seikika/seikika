<script setup lang="ts">
import { hrefTo } from "../lib/nav";
import { useReading } from "../lib/workspace";
/** A link the report cannot read, with the two ways back in (`notFound`). */
defineProps<{ message: string }>();
const reading = useReading();
</script>

<template>
  <section>
    <h2>{{ reading() ? "Not read yet" : "Not found" }}</h2>
    <p v-if="reading()" class="lede" role="status">{{ message + " The portal is still reading its sources, so it may come. This page then opens by itself." }}</p>
    <p v-else class="lede">{{ message + " The link may be from an older report." }}</p>
    <p><a :href="hrefTo('overview')">Go to the overview</a>{{ " · " }}<a :href="hrefTo('catalog')">Browse the catalog</a></p>
  </section>
</template>
