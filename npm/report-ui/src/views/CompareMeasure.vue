<script setup lang="ts">
/** One rule of a comparison factor: each product's value, the standing, how far apart and how it is scored. */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import BasisBadge from "../components/BasisBadge.vue";
import RichText from "../components/RichText.vue";
import StandingChip from "../components/StandingChip.vue";
import ValueLine from "../components/ValueLine.vue";
import WhyBlock from "../components/WhyBlock.vue";
import { basisOf } from "../lib/basis";
import { humanize, magnitudeText, measureLabel } from "../lib/compare";
import type { Comparison, RuleDef } from "../types";

const props = defineProps<{ c: Comparison; rule: string; rd: RuleDef; ids: readonly string[]; who: (id: string) => string }>();
const peer = computed(() => (props.c.peers || [])[0]);
const st = computed(() => (props.c.rules[props.rule] || {})[peer.value] || "unknown");
const chip = computed(() => st.value === "parity" ? "parity" : st.value === "unknown" ? "not measured" : props.who(props.c.subject) + " " + st.value);
// ValueLine and WhyBlock read optional strings; the manifest's nulls read the same as absent.
const valueRd = computed(() => props.rd as { unit?: string });
const whyDef = computed(() => props.rd as { rationale?: string; links?: { url?: string; title?: string }[] });
const mag = computed(() => magnitudeText(props.c, props.rule, props.rd, props.who));
const reads = computed(() => (props.c.reads || {})[props.rule] || []);
const scored = computed(() => reads.value.length
  ? "The benchmark harness recorded " + reads.value.map(f => "“" + ((props.c.fields || {})[f] || humanize(f)).replace(/\.$/, "") + "”").join(" and ") + " for each product, on the versions and machine under "
  : "Scored on the versions and machine under ");
</script>

<template>
  <div class="measure">
    <div class="mt">{{ measureLabel(c, rule) }}<small><code>{{ rule }}</code><BasisBadge :basis="basisOf(rd)" mini /><span v-if="rd.better">{{ rd.better + " is better" }}</span></small></div>
    <ValueLine :c="c" :rule="rule" :rd="valueRd" :ids="ids" :who="who" />
    <div class="ms"><StandingChip :standing="st" :text="chip" /><span v-if="mag" class="mag">{{ mag }}</span></div>
    <div class="full">
      <WhyBlock :def="whyDef" />
      <details>
        <summary>How it is scored</summary>
        <p class="sub" style="margin:6px 0 0">{{ scored }}<a :href="hrefTo('compare')">How it was measured</a>{{ ". " + (rd.better ? "The " + rd.better + " value is ahead." : "Passing beats failing.") }}</p>
        <div class="cel" aria-label="Expression">{{ rd.check + (rd.value ? "\nvalue: " + rd.value : "") }}</div>
      </details>
      <p v-if="rd.fix && st === 'behind'" class="sub" style="margin:4px 0 0"><b>What would close it: </b><RichText :text="rd.fix" /></p>
    </div>
  </div>
</template>
