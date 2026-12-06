<script setup lang="ts">
/**
 * The members of a folded group, each a link, so a reader can open one without unfolding it (`memberLinks`).
 * It sits after the details element: links inside a summary would nest interactive controls.
 */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import { enc } from "../lib/href";
import { shortId } from "../lib/rings";

const props = defineProps<{ ids: readonly string[]; sized?: { order: string; first: string } }>();
const cut = computed(() => props.ids.length > 8 ? 6 : props.ids.length);
const members = computed(() => props.ids.slice(0, cut.value).map(id => {
  const name = shortId(id);
  // Two files named check.go are told apart by their paths.
  const twin = props.ids.some(other => other !== id && shortId(other) === name);
  return { id, text: twin ? id.replace(/^[^:]*:/, "") : name };
}));
</script>

<template>
  <div class="members">{{ sized ? "In it, " + sized.order + ": " : "In it: " }}<template v-for="(m, i) in members" :key="m.id"><template
    v-if="i === 0 && sized && sized.first"><a :href="hrefTo('entity/' + enc(m.id))">{{ m.text }}</a>{{ " (" + sized.first + ")" + (i < cut - 1 ? "," : "") }}</template><template
    v-else>{{ i ? " " : "" }}<span style="white-space:nowrap"><a :href="hrefTo('entity/' + enc(m.id))">{{ m.text }}</a>{{ i < cut - 1 ? "," : "" }}</span></template></template>{{ ids.length > cut ? " and " + (ids.length - cut) + " more" : "" }}</div>
</template>
