<script setup lang="ts">
/** Copies a text and says so. A browser that refuses is named, because a button that does nothing looks broken. */
import { onUnmounted, ref } from "vue";

const props = defineProps<{ text: string; what: string }>();
const notice = ref("");
let timer: ReturnType<typeof setTimeout> | undefined;
async function copy() {
  clearTimeout(timer);
  try {
    await navigator.clipboard.writeText(props.text);
    notice.value = "Copied";
    timer = setTimeout(() => { notice.value = ""; }, 4000);
  } catch { notice.value = "Your browser did not allow copying. Select the text instead."; }
}
onUnmounted(() => clearTimeout(timer));
</script>

<template>
  <span class="sub" role="status">{{ notice }}</span>
  <button type="button" class="sk-button" data-size="sm" :aria-label="'Copy ' + what" @click="copy">Copy</button>
</template>
