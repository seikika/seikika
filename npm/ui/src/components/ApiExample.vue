<script setup lang="ts">
/** An example body: the definition's own, or one made from its schema and labelled so. */
import { computed } from "vue";
import type { Json } from "../api";
import { exampleFrom, type Direction } from "../api-example";
import CopyButton from "./CopyButton.vue";

const props = defineProps<{ body: Json; direction: Direction }>();
const made = computed(() => props.body.example ? undefined : exampleFrom(props.body.type, props.body.schema, props.direction));
const shown = computed<string | undefined>(() => props.body.example || made.value);
</script>

<template>
  <figure v-if="shown" class="api-example">
    <figcaption>
      <span><strong>Example {{ direction }}</strong>{{ " " }}<span v-if="made" class="sub">Made from the schema, so the values are placeholders.</span></span>
      <CopyButton :text="shown" :what="'example ' + direction" />
    </figcaption>
    <pre tabindex="0"><code>{{ shown }}</code></pre>
  </figure>
</template>
