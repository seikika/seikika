<script setup lang="ts">
/** A reason's first sentence, the rest in a span a clamped list hides, so nothing is cut mid-sentence (`whyFirst`). */
import { computed } from "vue";
import { firstSentence } from "../lib/words";
import RichText from "./RichText.vue";

const props = defineProps<{ text: string }>();
const first = computed(() => firstSentence(props.text));
const rest = computed(() => String(props.text).trim().slice(first.value.length).trim());
</script>

<template>
  <span class="why"><RichText :text="first" /><span v-if="rest" class="rest">{{ " " }}<RichText :text="rest" /></span></span>
</template>
