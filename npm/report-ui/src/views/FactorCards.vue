<script setup lang="ts">
/** Comparison factors as cards, behind first: the standing, the rule tally as a bar and the widest lead (`factorCards`). */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import RichText from "../components/RichText.vue";
import StandingChip from "../components/StandingChip.vue";
import { cmpWord, measureLabel, ruleValue } from "../lib/compare";
import { enc } from "../lib/href";
import { UNSCORED } from "../lib/levels";
import { useGrown } from "../lib/motion";
import { title } from "../lib/rings";
import { factorChip, standingColor } from "../lib/tracks";
import { firstSentence, lowerFirst, plural } from "../lib/words";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; names: readonly string[]; current?: string }>();
const grown = useGrown();

// The number a factor leads with: rules behind, else ahead, else at parity; both when it is ahead on some and behind on
// others; or, before any record, that none has values.
function tallyPhrase(n: Record<string, number>, total: number, key: string) {
  if (n.unknown === total) return "Not measured: none of " + plural(total, "rule") + " has values";
  if (n.behind && n.ahead) return n.ahead + " ahead, " + n.behind + " behind, of " + plural(total, "rule");
  return (n[key] || 0) + " of " + plural(total, "rule") + " " + (key === "parity" ? "at parity" : key);
}

const cards = computed(() => {
  const all = props.data.comparisons || {};
  const order = { behind: 0, unknown: 1, parity: 2, ahead: 3 };
  const verdictOf = (n: string) => {
    const c = all[n];
    return (c.verdict || {})[(c.peers || [])[0]] || "unknown";
  };
  return props.names.slice()
    .sort((a, b) => order[verdictOf(a)] - order[verdictOf(b)] || title(props.data, a).localeCompare(title(props.data, b)))
    .map(n => {
      const c = all[n];
      const def = (props.data.scorecards || {})[n] || ({} as Partial<ReportData["scorecards"][string]>);
      const peer = (c.peers || [])[0];
      const v = verdictOf(n);
      const counts: Record<string, number> = { ahead: 0, parity: 0, behind: 0, unknown: 0 };
      for (const r of Object.keys(c.rules || {})) {
        const x = (c.rules[r] || {})[peer] || "unknown";
        counts[x] = (counts[x] || 0) + 1;
      }
      const segs = ["ahead", "parity", "behind", "unknown"].filter(k => counts[k]).map(k => ({ k, n: counts[k], color: k === "unknown" ? UNSCORED : standingColor(k) }));
      const tallyText = segs.map(s => s.n + " " + s.k).join(" · ");
      // Every card leads with the same number, rules behind (else ahead, else at parity); its widest measured lead follows.
      let best: { ratio: number; r: string; word: string } | null = null;
      for (const r of Object.keys(c.rules || {})) {
        const rd = (def.rules || {})[r] || ({} as { better?: string; unit?: string });
        if ((c.rules[r] || {})[peer] !== "ahead" || !rd.better) continue;
        const x = ruleValue(c, r, c.subject);
        const y = ruleValue(c, r, peer);
        if (typeof x !== "number" || typeof y !== "number" || x <= 0 || y <= 0) continue;
        const ratio = Math.max(x, y) / Math.min(x, y);
        if (!best || ratio > best.ratio) best = { ratio, r, word: cmpWord(rd, rd.better === "lower") };
      }
      const total = Object.keys(c.rules || {}).length;
      const fxKey = counts.behind ? "behind" : counts.ahead ? "ahead" : "parity";
      const lead = best as { ratio: number; r: string; word: string } | null;
      return {
        n, v, segs, tallyText, total,
        name: def.title || n,
        chip: factorChip(v, counts, total),
        fxClass: counts.unknown === total ? "unmeasured" : counts.behind && counts.ahead ? "mixed" : undefined,
        fx: total ? tallyPhrase(counts, total, fxKey) : null,
        widest: lead ? "widest lead: " + lowerFirst(measureLabel(c, lead.r)) + ", " + (lead.ratio >= 10 ? Math.round(lead.ratio).toLocaleString("en-US") : lead.ratio.toFixed(1)) + "× " + lead.word : null,
        blurb: def.rationale || def.description ? firstSentence(def.rationale || def.description) : null,
      };
    });
});
</script>

<template>
  <div class="factors">
    <a v-for="card in cards" :key="card.n" :href="hrefTo('compare/' + enc(card.n))" class="factor" :style="{ '--st': standingColor(card.v) }" :aria-current="card.n === current ? 'true' : undefined">
      <div class="fh"><span>{{ card.name }}</span><StandingChip :standing="card.v" :text="card.chip" /></div>
      <div v-if="card.fx" class="fx"><b :class="card.fxClass">{{ card.fx }}</b><span v-if="card.widest">{{ card.widest }}</span></div>
      <p v-if="card.blurb"><RichText :text="card.blurb" /></p>
      <div class="fbar">
        <div class="bar xs" role="img" :aria-label="'Rules: ' + card.tallyText"><span v-for="s in card.segs" :key="s.k" :style="{ flexGrow: grown ? s.n : 0, flexBasis: 0, background: s.color }"></span></div>
        <span class="fc">{{ card.tallyText }}</span>
      </div>
    </a>
  </div>
</template>
