<script setup lang="ts">
/** An example body: the definition's own, or one made from its schema and labelled so. */
import { computed, onUnmounted, ref } from "vue";
import type { Json } from "../api";
import { exampleFrom, type Direction } from "../api-example";

const props = defineProps<{ body: Json; direction: Direction }>();
const made = computed(() => props.body.example ? undefined : exampleFrom(props.body.type, props.body.schema, props.direction));
const shown = computed<string | undefined>(() => props.body.example || made.value);
const notice = ref("");
let timer: ReturnType<typeof setTimeout> | undefined;
async function copy() {
  clearTimeout(timer);
  try {
    await navigator.clipboard.writeText(shown.value!);
    notice.value = "Copied";
    timer = setTimeout(() => { notice.value = ""; }, 4000);
  } catch { notice.value = "Your browser did not allow copying. Select the text instead."; }
}
onUnmounted(() => clearTimeout(timer));
</script>

<template>
  <figure v-if="shown" class="api-example">
    <figcaption>
      <span><strong>Example {{ direction }}</strong>{{ " " }}<span v-if="made" class="sub">Made from the schema, so the values are placeholders.</span></span>
      <span class="sub" role="status">{{ notice }}</span>
      <button type="button" class="sk-button" data-size="sm" :aria-label="'Copy example ' + direction" @click="copy">Copy</button>
    </figcaption>
    <pre tabindex="0"><code>{{ shown }}</code></pre>
  </figure>
</template>
