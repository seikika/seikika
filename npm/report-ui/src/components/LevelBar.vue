<script setup lang="ts">
/**
 * Entities by level as one bar (`barEl`). Skipped entities are out of scope, so they take no length.
 * With `hrefFor`, a click on a segment opens the entities at its level, so a reader can open the 24
 * at gold. The segments are too thin to be focus targets, so the bar stays an image to assistive
 * tech and the keyboard: pair it with the counts as links (`PartsLegend`, or a tile's mix line).
 */
import { computed } from "vue";
import type { Part } from "../lib/bars";
import { fill } from "../lib/levels";
import { useGrown } from "../lib/motion";

const props = defineProps<{
  parts: readonly (Part & { label?: string })[]; cls?: string; label?: string;
  /** The address listing the entities at a level, or undefined where there is none to open. */
  hrefFor?: (level: string, part: Part) => string | undefined;
}>();
const grown = useGrown();
const shown = computed(() => props.parts.filter(p => p.level !== "skipped"));
const name = (p: Part & { label?: string }) => p.label || p.level;
const aria = computed(() => props.label || shown.value.map(p => p.n + " " + name(p) + (p.hollow ? " not assessed" : p.unrun ? " provisional" : "")).join(", ") || "no entities scored yet");
const linked = computed(() => Boolean(props.hrefFor) && shown.value.some(p => props.hrefFor!(p.level, p)));
function segment(p: Part & { label?: string }) {
  const base = { flexGrow: grown.value ? p.n : 0, flexBasis: 0 };
  if (p.hollow) return { class: "hollow", style: { ...base, "--seg": fill(p.level) }, title: name(p) + ": " + p.n + ", not assessed by an agent yet" };
  if (p.unrun) return { class: "unrun", style: { ...base, "--seg": fill(p.level) }, title: name(p) + ": " + p.n + ", provisional: checks it needs were not run in this build" };
  if (p.level === "unscored") return { class: "unscored", style: base, title: "not scored: " + p.n };
  return { class: undefined, style: { ...base, background: fill(p.level) }, title: name(p) + ": " + p.n };
}
function link(p: Part & { label?: string }) {
  const href = props.hrefFor?.(p.level, p);
  if (!href) return segment(p);
  const s = segment(p);
  return { ...s, "data-href": href, title: s.title + " (click to open the list)" };
}
function open(event: MouseEvent) {
  const href = (event.target as HTMLElement | null)?.closest<HTMLElement>("[data-href]")?.dataset.href;
  if (!href) return;
  event.preventDefault();
  if (event.metaKey || event.ctrlKey) window.open(href, "_blank", "noopener");
  else window.location.assign(href);
}
</script>

<template>
  <div v-if="linked" :class="(cls ? 'bar ' + cls : 'bar') + ' bar-linked'" role="img" :aria-label="aria" @click="open"><span v-for="(p, i) in shown" :key="i" v-bind="link(p)"></span></div>
  <div v-else :class="cls ? 'bar ' + cls : 'bar'" role="img" :aria-label="aria"><span v-for="(p, i) in shown" :key="i" v-bind="segment(p)"></span></div>
</template>
