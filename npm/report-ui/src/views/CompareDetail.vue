<script setup lang="ts">
/** One comparison factor: its verdict, its rules behind first with parity folded, and every factor beside it (`compareDetail`). */
import { hrefTo } from "../lib/nav";
import { computed, ref } from "vue";
import BasisKey from "../components/BasisKey.vue";
import RefLinks from "../components/RefLinks.vue";
import RichText from "../components/RichText.vue";
import StandingChip from "../components/StandingChip.vue";
import { basisCounts } from "../lib/basis";
import { TIMED_UNITS, setupBrief } from "../lib/compare";
import { standingPhrase } from "../lib/tracks";
import { plural } from "../lib/words";
import type { ReportData, RuleDef } from "../types";
import CompareMeasure from "./CompareMeasure.vue";
import HeadToHead from "./HeadToHead.vue";

const props = defineProps<{ data: ReportData; name: string; names: readonly string[]; who: (id: string) => string }>();

// The number a factor leads with: rules behind, else ahead, else at parity; both when it is ahead on some and behind on
// others; or, before any record, that none has values.
function tallyPhrase(n: Record<string, number | undefined>, total: number, key: string) {
  if (n.unknown === total) return "Not measured: none of " + plural(total, "rule") + " has values";
  if (n.behind && n.ahead) return n.ahead + " ahead, " + n.behind + " behind, of " + plural(total, "rule");
  return (n[key] || 0) + " of " + plural(total, "rule") + " " + (key === "parity" ? "at parity" : key);
}

const all = computed(() => props.data.comparisons || {});
const c = computed(() => all.value[props.name]);
const def = computed(() => (props.data.scorecards || {})[props.name] || ({} as Partial<ReportData["scorecards"][string]>));
const defRules = computed(() => def.value.rules || ({} as Record<string, RuleDef>));
const peer = computed(() => (c.value.peers || [])[0]);
const ids = computed(() => [c.value.subject].concat(c.value.peers || []));
const v = computed(() => (c.value.verdict || {})[peer.value] || "unknown");
const standingOf = (r: string) => (c.value.rules[r] || {})[peer.value] || "unknown";
const rules = computed(() => {
  const order = { behind: 0, unknown: 1, ahead: 2, parity: 3 };
  return Object.keys(defRules.value).sort((a, b) => order[standingOf(a)] - order[standingOf(b)] || a.localeCompare(b));
});
// Parity sorts last; when it is most of a long factor, it folds so the rules that differ lead.
const atParity = computed(() => rules.value.filter(r => standingOf(r) === "parity").length);
const fold = computed(() => atParity.value >= 3 && atParity.value < rules.value.length);
const shownRules = computed(() => fold.value ? rules.value.slice(0, rules.value.length - atParity.value) : rules.value);
const foldedRules = computed(() => rules.value.slice(rules.value.length - atParity.value));
const parityOpen = ref(false);

// Numeric setup facts (a corpus size, a run count) parameterise timed runs; a factor with no timed
// rule was probed once, so only the builds it probed apply.
const timed = computed(() => Object.values(defRules.value).some(rd => TIMED_UNITS.indexOf(String(rd.unit || "").toLowerCase()) >= 0));
const brief = computed(() => {
  const read: Record<string, boolean> = {};
  for (const n of props.names) {
    for (const fs of Object.values((all.value[n] || {}).reads || {})) for (const f of fs || []) read[f] = true;
  }
  const facts = c.value.facts || {};
  const context: Record<string, boolean> = {};
  for (const id of ids.value) {
    for (const f of Object.keys(facts[id] || {})) if (!read[f] && f !== "title") context[f] = true;
  }
  if (!timed.value) {
    for (const f of Object.keys(context)) if (ids.value.some(id => typeof (facts[id] || {})[f] === "number")) delete context[f];
  }
  return setupBrief(context, ids.value, facts, props.who) as string[];
});
const tallyBy = computed(() => {
  const m = new Map<string, number>();
  for (const r of rules.value) m.set(standingOf(r), (m.get(standingOf(r)) || 0) + 1);
  return m;
});
const tallyNote = computed(() => {
  const t = tallyBy.value;
  const key = t.get("behind") ? "behind" : t.get("ahead") ? "ahead" : "parity";
  return rules.value.length ? " · " + tallyPhrase({ unknown: t.get("unknown") || 0, behind: t.get("behind"), ahead: t.get("ahead"), parity: t.get("parity") }, rules.value.length, key) : "";
});
const allUnknown = computed(() => rules.value.length > 0 && (tallyBy.value.get("unknown") || 0) === rules.value.length);
const chip = computed(() => allUnknown.value ? tallyNote.value.slice(3) : standingPhrase(props.who(c.value.subject), v.value, props.who(peer.value)) + tallyNote.value);
const bases = computed(() => basisCounts(def.value.rules));
const heading = computed(() => def.value.title || props.name);
const defLinks = computed(() => def.value.links || []);
</script>

<template>
  <div>
    <section :class="bases.judged || !bases.measured ? undefined : 'allmeasured'" data-focus="">
      <nav class="crumb" aria-label="Breadcrumb"><a :href="hrefTo('compare')">Compare</a>{{ " / " + heading }}</nav>
      <div class="head"><h2 tabindex="-1">{{ heading }}</h2><StandingChip :standing="v" :text="chip" /></div>
      <p v-if="brief.length" class="sub provenance"><b>{{ timed ? "Timed on: " : "Probed once on: " }}</b>{{ brief.join(" · ") + ". " + (/\+uncommitted\b/.test(brief.join(" ")) ? "“+uncommitted” means the harness had local changes when it ran, so a rerun from that commit may differ. " : "") }}<a :href="hrefTo('compare')">How it was measured, and who checked it →</a></p>
      <p v-if="def.description" class="lede"><RichText :text="def.description" /></p>
      <div v-if="def.rationale || defLinks.length" class="rationale"><b>Why this factor matters</b><div v-if="def.rationale"><RichText :text="def.rationale" /></div><RefLinks :links="defLinks" /></div>
      <p v-if="allUnknown" class="sub">None of these rules has a value for both products yet, so this factor has no verdict.</p>
      <p v-else class="sub">{{ "Each rule scores both products. Where both have a measured value, the better value decides; otherwise passing beats failing. By the strict count, " + who(c.subject) + " is behind on the factor if it is behind on any rule; by the majority count, it follows whichever side more of the rules are on. This comparison's verdict is the " + (c.verdictRule === "majority" ? "majority" : "strict") + " count." }}</p>
      <BasisKey :counts="bases" />
      <div><CompareMeasure v-for="r in shownRules" :key="r" :c="c" :rule="r" :rd="defRules[r]" :ids="ids" :who="who" /></div>
      <details v-if="fold" class="parity-fold" @toggle="parityOpen = ($event.target as HTMLDetailsElement).open">
        <summary>{{ (parityOpen ? "Hide the " : "Show the ") + atParity + " rules at parity (neither product leads)" }}</summary>
        <CompareMeasure v-for="r in foldedRules" :key="r" :c="c" :rule="r" :rd="defRules[r]" :ids="ids" :who="who" />
      </details>
    </section>
    <section>
      <div class="head"><h2>Every factor</h2><a :href="hrefTo('compare')">← Back to the summary</a></div>
      <div class="h2h-wide"><HeadToHead :data="data" :all="all" :names="names" :peer="peer" :current="name" /></div>
    </section>
  </div>
</template>
