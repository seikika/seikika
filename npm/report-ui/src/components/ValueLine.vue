<script setup lang="ts">
/** Each product's value on one comparison rule, a bar for numbers, colour on the leader only (`valueLine`). */
import { computed } from "vue";
import { num, ruleValue } from "../lib/compare";
import { useGrown } from "../lib/motion";

const props = defineProps<{ c: any; rule: string; rd: { unit?: string }; ids: readonly string[]; who: (id: string) => string }>();
const grown = useGrown();
const view = computed(() => {
  const c = props.c, r = props.rule;
  const vals = props.ids.map(id => ruleValue(c, r, id));
  const numeric = vals.every(v => v == null || typeof v === "number");
  const peer = (c.peers || [])[0];
  const st = (c.rules[r] || {})[peer];
  const leader = st === "ahead" ? c.subject : st === "behind" ? peer : null;
  const max = Math.max(...vals.filter((v): v is number => typeof v === "number"), 0);
  return {
    yesNo: vals.every(v => typeof v === "boolean"),
    rows: props.ids.map((id, i) => {
      const outcome = (((c.scores || {})[id] || {}).rules || {})[r] || "unknown";
      const v = vals[i];
      const text = v == null
        ? outcome === "pass" ? "✓ meets it" : outcome === "fail" ? "✗ misses it" : "not measured"
        : typeof v === "boolean" ? (v ? "✓ yes" : "✗ no") : typeof v === "number" ? num(v) + (props.rd.unit ? " " + props.rd.unit : "") : String(v);
      return {
        id, text, lead: id === leader,
        color: id === leader ? "var(--pass)" : st === "parity" ? "var(--muted)" : "var(--faint)",
        width: numeric && typeof v === "number" && max > 0 ? Math.max(2, (v / max) * 100) : null,
        // Colour marks the leader only; the rule's absolute bar, when it has one, is in the hover text.
        title: outcome === "pass" ? "Meets the rule's bar" : outcome === "fail" ? "Misses the rule's bar" : "",
      };
    }),
  };
});
</script>

<template>
  <div :class="'vals' + (view.yesNo ? ' yn' : '')">
    <div v-for="row in view.rows" :key="row.id" class="val">
      <span class="who" :title="who(row.id)">{{ who(row.id) }}</span>
      <span v-if="row.width != null" class="vb"><span :style="{ background: row.color, width: grown ? row.width + '%' : undefined }"></span></span>
      <span v-else></span>
      <span :class="'v ' + (row.lead ? 'pass' : '')" :title="row.title">{{ row.text }}</span>
    </div>
  </div>
</template>
