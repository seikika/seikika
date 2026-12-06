<script setup lang="ts">
/** Entities by level as one bar (`barEl`). Skipped entities are out of scope, so they take no length. */
import { computed } from "vue";
import type { Part } from "../lib/bars";
import { fill } from "../lib/levels";
import { useGrown } from "../lib/motion";

const props = defineProps<{ parts: readonly (Part & { label?: string })[]; cls?: string; label?: string }>();
const grown = useGrown();
const shown = computed(() => props.parts.filter(p => p.level !== "skipped"));
const name = (p: Part & { label?: string }) => p.label || p.level;
const aria = computed(() => props.label || shown.value.map(p => p.n + " " + name(p) + (p.hollow ? " not assessed" : p.unrun ? " provisional" : "")).join(", ") || "no entities scored yet");
function segment(p: Part & { label?: string }) {
  const base = { flexGrow: grown.value ? p.n : 0, flexBasis: 0 };
  if (p.hollow) return { class: "hollow", style: { ...base, "--seg": fill(p.level) }, title: name(p) + ": " + p.n + ", not assessed by an agent yet" };
  if (p.unrun) return { class: "unrun", style: { ...base, "--seg": fill(p.level) }, title: name(p) + ": " + p.n + ", provisional: checks it needs were not run in this build" };
  if (p.level === "unscored") return { class: "unscored", style: base, title: "not scored: " + p.n };
  return { class: undefined, style: { ...base, background: fill(p.level) }, title: name(p) + ": " + p.n };
}
</script>

<template>
  <div :class="cls ? 'bar ' + cls : 'bar'" role="img" :aria-label="aria"><span v-for="(p, i) in shown" :key="i" v-bind="segment(p)"></span></div>
</template>
