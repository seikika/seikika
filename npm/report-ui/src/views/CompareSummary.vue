<script setup lang="ts">
/**
 * A head-to-head comparison: the verdict and its counts, the factors, where the subject is behind, its widest
 * leads and how it was measured (`compare`, without a factor).
 */
import { hrefTo } from "../lib/nav";
import { computed, ref } from "vue";
import BasisBadge from "../components/BasisBadge.vue";
import BasisKey from "../components/BasisKey.vue";
import RefLinks from "../components/RefLinks.vue";
import RichText from "../components/RichText.vue";
import ValueLine from "../components/ValueLine.vue";
import { basisCounts, basisOf } from "../lib/basis";
import { cmpWord, humanize, measureLabel, num, ruleValue, setupBrief } from "../lib/compare";
import { sourceLabel } from "../lib/federation";
import { enc } from "../lib/href";
import { countWords, title } from "../lib/rings";
import { trackPath } from "../lib/routes";
import { ruleTitle } from "../lib/rules";
import { STANDING_MARK, byMajority, standingBy, standingColor } from "../lib/tracks";
import { andList, firstSentence, lowerFirst, plural, sentences } from "../lib/words";
import type { Comparison, ReportData, RuleDef } from "../types";
import FactorCards from "./FactorCards.vue";
import HeadToHead from "./HeadToHead.vue";

const props = defineProps<{ data: ReportData; names: readonly string[]; who: (id: string) => string }>();
type Tally = { ahead: number; parity: number; behind: number; unknown: number };
type Side = "ahead" | "parity" | "behind";
const SIDES: Side[] = ["ahead", "parity", "behind"];

const D = computed(() => props.data);
const all = computed(() => D.value.comparisons || {});
const first = computed(() => all.value[props.names[0]]);
const subject = computed(() => first.value.subject);
const peer = computed(() => (first.value.peers || [])[0]);
const ids = computed(() => [subject.value].concat(first.value.peers || []));
const ruleKeys = (n: string) => Object.keys(all.value[n].rules || {});
const standingOf = (n: string, r: string) => (all.value[n].rules[r] || {})[peer.value];
const verdictOf = (n: string) => (all.value[n].verdict || {})[peer.value] || "unknown";
const ruleDef = (n: string, r: string) => (((D.value.scorecards || {})[n] || {}).rules || {})[r] || ({} as Partial<RuleDef>);
const link = (n: string) => hrefTo("compare/" + enc(n));

const counts = computed(() => {
  const k: Tally = { ahead: 0, parity: 0, behind: 0, unknown: 0 };
  for (const n of props.names) k[verdictOf(n)]++;
  return k;
});
const unmeasured = computed(() => counts.value.unknown >= props.names.length);
const behindNames = computed(() => props.names.filter(n => verdictOf(n) === "behind"));
const ruleStats = computed(() => {
  const ruleCounts = { ahead: 0, parity: 0, behind: 0 };
  let ruleTotal = 0;
  const behindRules: Record<string, number> = {};
  for (const n of props.names) {
    behindRules[n] = 0;
    for (const r of ruleKeys(n)) {
      const v = standingOf(n, r);
      ruleTotal++;
      if (v in ruleCounts) ruleCounts[v as Side]++;
      if (v === "behind") behindRules[n]++;
    }
  }
  return { ruleCounts, ruleTotal, behindRules };
});

// A factor count alone overstates a lead built on parity, so the headline pairs it with rules.
const verdict = computed(() => {
  const names = props.names;
  const majority = byMajority(D.value, names);
  const both = { strict: { ahead: 0, parity: 0, behind: 0, unknown: 0 }, majority: { ahead: 0, parity: 0, behind: 0, unknown: 0 } };
  for (const n of names) {
    const k: Tally = { ahead: 0, parity: 0, behind: 0, unknown: 0 };
    for (const r of ruleKeys(n)) {
      const v = standingOf(n, r);
      k[v in k ? (v as keyof Tally) : "unknown"]++;
    }
    both.strict[standingBy(k, false)]++;
    both.majority[standingBy(k, true)]++;
  }
  const tallyOf = (c: Tally) => "ahead on " + c.ahead + " of " + plural(names.length, "factor") + (c.behind ? ", behind on " + c.behind : "") + (c.parity ? ", at parity on " + c.parity : "") + (c.unknown ? ", " + c.unknown + " not measured" : "");
  const strictWords = tallyOf(both.strict);
  const majorityWords = tallyOf(both.majority);
  // The headline is the declared verdict; the other count follows once, as a secondary line.
  const verdictWords = majority ? majorityWords : strictWords;
  const countsDiffer = !unmeasured.value && strictWords !== majorityWords;
  const countName = majority ? "majority" : "strict";
  const otherName = majority ? "strict" : "majority";
  return {
    countName,
    headline: unmeasured.value
      ? "Not measured yet: none of the " + plural(names.length, "factor") + " has values for both products."
      : "Ahead on " + verdictWords.slice("ahead on ".length) + ", by the " + countName + " count.",
    // The other count keeps its own name. It sits in the disclosure, with the method, so the hero stays the verdict.
    otherCount: unmeasured.value
      ? null
      : countsDiffer ? "By the " + otherName + " count, " + (majority ? countWords(both.strict, "strict") : countWords(both.majority)) + "." : "The " + otherName + " count agrees.",
  };
});
const lean = computed(() => counts.value.behind > counts.value.ahead ? "behind" : counts.value.ahead > counts.value.behind ? "ahead" : "parity");
const behindTail = computed(() => {
  const bn = behindNames.value;
  if (bn.length === 1) {
    const rules = ruleKeys(bn[0]).filter(r => standingOf(bn[0], r) === "behind").sort().map(r => ruleTitle(bn[0], r));
    return ": " + andList(rules) + ". If your teams rely on those, start with " + title(D.value, bn[0]) + ".";
  }
  return ": if your teams rely on what those factors measure, read them first.";
});
const mixedOf = (k: Side) => unmeasured.value ? 0 : props.names.filter(n => {
  const vs = ruleKeys(n).map(r => standingOf(n, r));
  return verdictOf(n) === k && vs.indexOf("ahead") >= 0 && vs.indexOf("behind") >= 0;
}).length;

// The setup: facts no rule reads (version, corpus, harness, runs) describe how it was measured.
const facts = computed(() => first.value.facts || {});
const setup = computed(() => {
  const read: Record<string, boolean> = {};
  const fields: Record<string, string | null> = {};
  for (const n of props.names) {
    for (const fs of Object.values(all.value[n].reads || {})) for (const f of fs || []) read[f] = true;
    Object.assign(fields, all.value[n].fields || {});
  }
  const context: Record<string, boolean> = {};
  for (const id of ids.value) {
    for (const f of Object.keys(facts.value[id] || {})) if (!read[f] && f !== "title") context[f] = true;
  }
  const show = (v: unknown) => typeof v === "number" ? num(v) : typeof v === "boolean" ? (v ? "yes" : "no") : String(v);
  const rows = Object.keys(context).sort().map(f => {
    const vals = ids.value.map(id => (facts.value[id] || {})[f]);
    const same = vals.every(v => JSON.stringify(v) === JSON.stringify(vals[0]));
    return {
      f,
      label: humanize(f),
      same: same ? show(vals[0]) : null,
      each: ids.value.map((id, i) => vals[i] == null ? null : { id, who: props.who(id) + ": ", value: show(vals[i]) }).filter(x => x != null),
      field: fields[f] || null,
      uncommitted: vals.some(v => /\+uncommitted\b/.test(String(v))),
    };
  });
  return { context, rows };
});
const trackName = computed(() => ((D.value.scorecards || {})[props.names[0]] || {}).track || undefined);
const track = computed(() => trackName.value ? (D.value.tracks || {})[trackName.value] : undefined);
const bases = computed(() => {
  const b = { measured: 0, judged: 0 };
  for (const n of props.names) {
    const k = basisCounts(((D.value.scorecards || {})[n] || {}).rules);
    b.measured += k.measured;
    b.judged += k.judged;
  }
  return b;
});
// The hero carries the description's first sentence; the method section continues from there.
const prose = computed(() => {
  const desc = (track.value && track.value.description) || "";
  const lead: string = desc ? firstSentence(desc) : "";
  const rest = lead ? desc.trim().slice(lead.length).trim() : "";
  // A "Not covered:" sentence is the scope a reader needs before trusting the verdict, so it moves up beside the method.
  // It sits in the hero, beside the tally: a reader who stops at the verdict still sees what was not measured.
  const all: string[] = rest ? sentences(rest) : [];
  const scope = all.filter(x => /^Not (covered|measured)\s*:/i.test(x))[0];
  return { lead, scope, rest: all.filter(x => x !== scope) };
});
const brief = computed(() => setupBrief(setup.value.context, ids.value, facts.value, props.who) as string[]);
const trackLinks = computed(() => (track.value && track.value.links) || []);
const hasSources = computed(() => !!track.value && trackLinks.value.some(l => l && /^https?:\/\//.test(l.url || "")));

const behindRows = computed(() => {
  const behindBases: Record<string, boolean> = {};
  for (const n of props.names) for (const r of ruleKeys(n)) if (standingOf(n, r) === "behind") behindBases[basisOf(ruleDef(n, r))] = true;
  const oneBasis = Object.keys(behindBases).length === 1 ? (Object.keys(behindBases)[0] as "measured" | "judged") : null;
  const rows: { n: string; c: Comparison; r: string; rd: Partial<RuleDef>; cardTitle: string }[] = [];
  const behindIn: string[] = [];
  for (const n of props.names) {
    const c = all.value[n];
    const def = (D.value.scorecards || {})[n] || ({} as Partial<ReportData["scorecards"][string]>);
    for (const r of ruleKeys(n)) {
      if (standingOf(n, r) !== "behind") continue;
      rows.push({ n, c, r, rd: ruleDef(n, r), cardTitle: def.title || n });
      if (behindIn.indexOf(n) < 0) behindIn.push(n);
    }
  }
  return { oneBasis, rows, behindIn };
});

// Measured gaps as ratios, widest first: where the subject leads, and where it trails.
type Ratio = { n: string; c: Comparison; r: string; rd: Partial<RuleDef>; a: number; b: number; ratio: number };
const ratioRows = (side: Side) => {
  const rows: Ratio[] = [];
  for (const n of props.names) {
    const c = all.value[n];
    for (const r of ruleKeys(n)) {
      const rd = ruleDef(n, r);
      if (standingOf(n, r) !== side || !rd.better) continue;
      const a = ruleValue(c, r, subject.value);
      const b = ruleValue(c, r, peer.value);
      if (typeof a !== "number" || typeof b !== "number" || a <= 0 || b <= 0) continue;
      rows.push({ n, c, r, rd, a, b, ratio: Math.max(a, b) / Math.min(a, b) });
    }
  }
  return rows.sort((x, y) => y.ratio - x.ratio);
};
const unitOf = (rd: Partial<RuleDef>, v: number) => num(v) + (rd.unit ? " " + rd.unit : "");
const times = (l: Ratio) => l.ratio >= 10 ? Math.round(l.ratio).toLocaleString("en-US") : l.ratio.toFixed(1);
const widest = (l: Ratio, gap: boolean) => ({
  n: l.n,
  what: lowerFirst(measureLabel(l.c, l.r)) + ", ",
  x: (gap ? STANDING_MARK.behind + " " : "") + times(l) + "× " + cmpWord(l.rd, l.a < l.b),
  tail: " (" + props.who(subject.value) + " " + unitOf(l.rd, l.a) + ", " + props.who(peer.value) + " " + unitOf(l.rd, l.b) + ").",
});
const tiles = (rows: Ratio[], gap: boolean) => rows.slice(0, 3).map(l => ({
  n: l.n,
  x: (gap ? STANDING_MARK.behind + " " : "") + times(l) + "×",
  dir: cmpWord(l.rd, l.a < l.b),
  what: measureLabel(l.c, l.r),
  sub: props.who(subject.value) + " " + unitOf(l.rd, l.a) + " vs " + props.who(peer.value) + " " + unitOf(l.rd, l.b) + " · " + title(D.value, l.n),
}));
const leadRows = computed(() => ratioRows("ahead"));
const gapRows = computed(() => ratioRows("behind"));
const widestLead = computed(() => leadRows.value[0] ? widest(leadRows.value[0], false) : null);
const widestGap = computed(() => gapRows.value[0] ? widest(gapRows.value[0], true) : null);
const leadTiles = computed(() => tiles(leadRows.value, false));
const gapTiles = computed(() => tiles(gapRows.value, true));

const factorsEl = ref<HTMLElement>();
const behindEl = ref<HTMLElement>();
const leadsEl = ref<HTMLElement>();
const methodEl = ref<HTMLElement>();
const jumps = computed(() => ([
  ["Factors", factorsEl],
  [unmeasured.value ? "Who leads" : "Behind", behindEl],
  ["Leads", leadRows.value.length ? leadsEl : null],
  ["Method", methodEl],
] as [string, typeof factorsEl | null][]).filter((j): j is [string, typeof factorsEl] => !!j[1]));
function scrollTo(target: HTMLElement | undefined) {
  target?.scrollIntoView({ behavior: "smooth", block: "start" });
}
</script>

<template>
  <div>
    <section class="cmp-hero" :style="{ '--st': standingColor(lean) }" data-focus="">
      <div class="cmp-main">
        <div class="kicker">{{ sourceLabel(data, data.comparisonSources?.[names[0]]) || "Head to head" }}</div>
        <h2 class="big">{{ who(subject) + " vs " + who(peer) }}</h2>
        <p class="verdict" style="margin:0;font-size:18px"><b>{{ verdict.headline }}</b><span v-if="behindNames.length">{{ " Behind on " }}<span v-for="(n, i) in behindNames" :key="n">{{ i ? ", " : "" }}<a :href="link(n)">{{ title(data, n) }}</a>{{ " (" + ruleStats.behindRules[n] + " of " + ruleKeys(n).length + " rules)" }}</span>{{ behindTail }}</span><template
          v-else>{{ unmeasured ? " Run the comparison's harness and commit its records to fill this in." : counts.unknown ? " Not behind on any measured factor." : " Never behind." }}</template></p>
        <p v-if="widestLead" class="cmp-lead"><b>Widest lead: </b><a :href="link(widestLead.n)">{{ widestLead.what }}<span class="lead-x">{{ widestLead.x }}</span></a>{{ widestLead.tail }}</p>
        <p v-if="widestGap" class="cmp-lead gaps"><b>Widest gap: </b><a :href="link(widestGap.n)">{{ widestGap.what }}<span class="lead-x">{{ widestGap.x }}</span></a>{{ widestGap.tail }}</p>
        <p v-if="unmeasured" class="rule-tally">{{ "Rule by rule: none of " + plural(ruleStats.ruleTotal, "rule") + " has values for both products yet." }}</p>
        <p v-else class="rule-tally">{{ "Rule by rule: " }}<b class="ahead">{{ ruleStats.ruleCounts.ahead + " ahead" }}</b>{{ " · " }}<b class="parity">{{ ruleStats.ruleCounts.parity + " at parity" }}</b>{{ " · " }}<b class="behind">{{ ruleStats.ruleCounts.behind + " behind" }}</b>{{ ". Factors are not weighted, so the factor count is a tally, not an overall score." }}</p>
        <p class="cmp-method" style="margin:8px 0 0"><b>Not covered: </b><RichText v-if="prose.scope" :text="prose.scope.replace(/^Not (covered|measured)\s*:\s*/i, '')" /><span v-else class="sub">not stated. The track's description has no “Not covered:” sentence.</span></p>
        <p class="cmp-method" style="margin:8px 0 0"><button class="link" @click="scrollTo(methodEl)">{{ track && track.description ? "The full method, and who checked it ↓" : "Versions, setup and sources ↓" }}</button></p>
        <div v-if="brief.length || hasSources" class="sub cmp-prov"><span v-if="hasSources" class="cmp-src"><b>Evidence: </b><RefLinks :links="trackLinks" :lead="false" /><template v-if="unmeasured">{{ " (no results are recorded in this build yet)" }}</template></span></div>
        <details class="sub cmp-def cmp-brief" style="margin:6px 0 0">
          <summary>How a factor and a rule are counted</summary>{{ "A factor is a scorecard that scores both products on the same rules. On a rule, a product is ahead when its measured value is better (within the rule's tolerance is parity) or it passes a bar the other misses. Factors are counted two ways on every portal. By the strict count, " + who(subject) + " is behind on a factor if it is behind on any one of its rules, and ahead if it is ahead on some and behind on none. By the majority count, it is ahead when it is ahead on more of the factor's rules than it is behind on, behind when it is behind on more, and at parity when they are even. Each comparison declares which count is its verdict; this one declares the " + verdict.countName + " count. A factor with any unmeasured rule is not measured. “Mixed” means ahead on some rules and behind on others; “narrowly ahead” means ahead on fewer than half of that factor's rules, at parity on the rest." }}<p
            v-if="verdict.otherCount" class="sub" style="margin:6px 0 0">{{ verdict.otherCount }}</p>
          <p class="cmp-method" style="margin:8px 0 0"><b>{{ prose.lead ? "Method: " : "How it was measured: " }}</b><RichText v-if="prose.lead" :text="prose.lead + ' '" /><template
            v-else>{{ (brief.length ? brief.join(" · ") + ". " : "") + "Every rule is " + (bases.judged ? "measured or agent-judged" : "measured by script") + ". " }}</template></p>
        </details>
      </div>
      <div class="cmp-side">
        <div class="kicker">{{ unmeasured ? "Factors" : "Verdict: " + verdict.countName + " count" }}</div>
        <div class="tally3">
          <div v-for="k in SIDES" :key="k"><strong :style="'color:' + (unmeasured ? 'var(--muted)' : standingColor(k))">{{ unmeasured ? "—" : String(counts[k]) }}</strong><span>{{ STANDING_MARK[k] + " " + k }}</span><small
            v-if="mixedOf(k)" class="mixed" title="Mixed means ahead on some of this factor's rules and behind on others.">{{ mixedOf(k) + (mixedOf(k) === 1 ? " of these is mixed" : " of these are mixed") }}</small></div>
        </div>
        <template v-if="!unmeasured">
          <div class="kicker" style="margin-top:10px">Rules</div>
          <div class="tally3 rules">
            <div v-for="k in SIDES" :key="k"><strong :style="'color:' + standingColor(k)">{{ String(ruleStats.ruleCounts[k]) }}</strong><span>{{ STANDING_MARK[k] + " " + k }}</span></div>
          </div>
        </template>
        <HeadToHead :data="data" :all="all" :names="names" :peer="peer" />
      </div>
    </section>
    <nav class="jump" aria-label="On this page"><span class="sub">On this page: </span><span v-for="(j, i) in jumps" :key="j[0]">{{ i ? " · " : "" }}<button class="link" @click="scrollTo(j[1].value)">{{ j[0] }}</button></span></nav>
    <section ref="factorsEl">
      <div class="head"><h2>Factors</h2><span class="sub">{{ unmeasured ? "By name" : "Behind first" }}</span></div>
      <FactorCards :data="data" :names="names" />
    </section>
    <section ref="behindEl">
      <div class="head"><h2>{{ unmeasured ? "Where each product leads (not measured yet)" : "Where " + who(subject) + " is behind" }}</h2><span
        v-if="behindRows.behindIn.length" class="sub">{{ plural(behindRows.rows.length, "rule") + (behindRows.oneBasis ? ", all " : "") }}<BasisBadge v-if="behindRows.oneBasis" :basis="behindRows.oneBasis" mini />{{ "; in full: " }}<template
          v-for="(n, i) in behindRows.behindIn" :key="n">{{ i ? ", " : "" }}<a :href="link(n)">{{ title(data, n) + " →" }}</a></template></span></div>
      <template v-if="gapRows.length">
        <p class="sub" style="margin:0 0 6px">Measured values only, largest ratio first; every rule behind is listed below.</p>
        <div class="leads gaps"><a v-for="(t, i) in gapTiles" :key="i" :href="link(t.n)" class="lead-tile"><span class="lead-x">{{ t.x }}</span>{{ " " }}<span class="lead-dir">{{ t.dir }}</span><span class="sr">:</span>{{ " " }}<span class="lead-what">{{ t.what }}</span><span class="sr">.</span>{{ " " }}<span class="sub">{{ t.sub }}</span></a></div>
      </template>
      <div v-if="behindRows.rows.length">
        <div v-for="row in behindRows.rows" :key="row.n + '/' + row.r" class="behind-row">
          <div>
            <div style="font-weight:650">{{ measureLabel(row.c, row.r) }}</div>
            <div class="sub"><a :href="link(row.n)">{{ row.cardTitle }}</a>{{ " · " }}<code>{{ row.r }}</code><template v-if="!behindRows.oneBasis">{{ " " }}<BasisBadge :basis="basisOf(row.rd)" mini /></template></div>
            <div class="bh-val"><ValueLine :c="row.c" :rule="row.r" :rd="row.rd as { unit?: string }" :ids="ids" :who="who" /></div>
          </div>
          <div>
            <p v-if="row.rd.rationale" class="why"><b>Why it matters: </b><RichText :text="row.rd.rationale" /><template v-if="(row.rd.links || []).length">{{ " " }}</template><RefLinks :links="row.rd.links" /></p>
            <p v-if="row.rd.fix" class="why bh-fix"><b>To close it: </b><RichText :text="row.rd.fix" /></p>
          </div>
        </div>
      </div>
      <p v-else-if="unmeasured" class="empty">Nothing to compare yet: no rule has values for both products.</p>
      <p v-else class="empty good">✓ Not behind on any rule.</p>
    </section>
    <section v-if="leadRows.length" ref="leadsEl">
      <div class="head"><h2>{{ "Where " + who(subject) + " leads by the most" }}</h2><span class="sub">Measured values only, largest ratio first</span></div>
      <div class="leads"><a v-for="(t, i) in leadTiles" :key="i" :href="link(t.n)" class="lead-tile"><span class="lead-x">{{ t.x }}</span>{{ " " }}<span class="lead-dir">{{ t.dir }}</span><span class="sr">:</span>{{ " " }}<span class="lead-what">{{ t.what }}</span><span class="sr">.</span>{{ " " }}<span class="sub">{{ t.sub }}</span></a></div>
    </section>
    <section ref="methodEl">
      <div class="head"><h2>How it was measured</h2><a v-if="track && trackName" :href="hrefTo(trackPath(data, trackName))">{{ "Track: " + (track.title || trackName) + " →" }}</a></div>
      <ul v-if="prose.rest.length" class="method-lede"><li v-for="(x, i) in prose.rest" :key="i"><RichText :text="x" /></li></ul>
      <div v-if="setup.rows.length" class="setup">
        <div v-for="row in setup.rows" :key="row.f">
          <b>{{ row.label }}</b>
          <span v-if="row.same != null">{{ row.same }}</span>
          <span v-else><span v-for="e in row.each" :key="e.id" style="display:block"><span class="sub">{{ e.who }}</span>{{ e.value }}</span></span>
          <small v-if="row.field" :title="row.field">{{ firstSentence(row.field) }}</small>
          <small v-if="row.uncommitted" class="warn-note">“+uncommitted”: the harness had local changes when it ran, so this exact code is not in the repository and a rerun from the commit may differ.</small>
        </div>
      </div>
      <p v-if="unmeasured" class="sub" style="margin:8px 0 0">Nothing is measured in this build. Once the harness runs and its records are committed, the rules are decided like this:</p>
      <BasisKey :counts="bases" />
    </section>
  </div>
</template>
