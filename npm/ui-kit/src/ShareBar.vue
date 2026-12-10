<script setup lang="ts">
import { computed } from "vue";
import { formatShare, segmentName, shareSegments, shareSummary, type SharePart } from "./share-bar";

/**
 * Parts of a whole as one bar and a legend, such as what a repository is written in. The legend
 * carries every number in words, so the colours only reinforce it. Each part may link to its page.
 */
interface Props {
  /** The parts, in any order; the bar sorts them largest first. */
  parts: SharePart[];
  /** What the whole is, for screen readers: "Share of code by language". */
  label: string;
  /** Parts shown before the rest fold into one. */
  max?: number;
  /** The words for the folded parts. */
  restLabel?: string;
  /** Where the folded parts are listed in full. */
  restHref?: string;
  /** A part's label to draw at full strength while the others are muted, such as the page's own language. */
  emphasis?: string;
  /** Leave the legend out, for a bar beside a number that already says what it is. */
  bare?: boolean;
}
const props = withDefaults(defineProps<Props>(), { max: 6, restLabel: "Others", restHref: undefined, emphasis: undefined, bare: false });
const segments = computed(() => shareSegments(props.parts, props.max, props.restLabel, props.emphasis));
const summary = computed(() => props.label + ": " + shareSummary(segments.value));
const muted = (label: string) => props.emphasis !== undefined && props.emphasis !== label;
</script>

<template>
  <div v-if="segments.length" class="sk-sharebar">
    <div class="sk-sharebar-track" role="img" :aria-label="summary">
      <span v-for="s in segments" :key="s.label" class="sk-sharebar-seg" :class="{ muted: muted(s.label) }"
        :style="{ flexGrow: s.share, background: s.color }" :title="s.label + ' ' + formatShare(s.share)"></span>
    </div>
    <ul v-if="!bare" class="sk-sharebar-legend">
      <li v-for="s in segments" :key="s.label" :class="{ muted: muted(s.label) }">
        <i class="sk-swatch" :style="{ background: s.color }" aria-hidden="true"></i>
        <a v-if="s.rest ? restHref : s.href" :href="s.rest ? restHref : s.href">{{ segmentName(s) }}</a>
        <span v-else>{{ segmentName(s) }}</span>
        <span class="sk-sharebar-pct">{{ formatShare(s.share) }}</span>
      </li>
    </ul>
  </div>
</template>
