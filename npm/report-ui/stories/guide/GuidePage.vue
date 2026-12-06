<script setup lang="ts">
/** One page of the style guide: a kicker, a title, a lede, an index of its sections, then the sections. */
import "./guide.css";

defineProps<{
  kicker: string;
  title: string;
  lede: string;
  /** Section ids and titles for the index. */
  sections?: [id: string, title: string][];
}>();
</script>

<template>
  <div class="seikika-ui sg">
    <article class="sg-inner">
      <header class="sg-head">
        <p class="sg-kicker">{{ kicker }}</p>
        <h1>{{ title }}</h1>
        <p class="sg-lede">{{ lede }}</p>
        <nav v-if="sections?.length" aria-label="On this page">
          <ul class="sg-toc">
            <li v-for="[id, label] in sections" :key="id"><a :href="'#' + id">{{ label }}</a></li>
          </ul>
        </nav>
      </header>
      <slot />
    </article>
  </div>
</template>
