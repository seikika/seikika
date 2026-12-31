<script setup lang="ts">
import { inject } from "vue";
import { standardFilters } from "../lib/standard-panel";
/**
 * A scorecard's page below its heading (`scorecard`): its status, what holds it, its most common
 * failures, its entities with filters, and what each level needs. Its parent supplies the enclosing
 * element. With `catalogId`, the jump bar also leads to the scorecard's catalog details.
 */
import { targetKinds, targetTitle } from "../lib/scorecard-target";
import { hrefTo, currentRoute, replaceRoute } from "../lib/nav";
import { computed, nextTick, ref, watch } from "vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import { scorecardRole } from "@seikika/ui/standard-role";
import BasisBadge from "../components/BasisBadge.vue";
import BasisInline from "../components/BasisInline.vue";
import BasisKey from "../components/BasisKey.vue";
import FloorPill from "../components/FloorPill.vue";
import LevelBadge from "../components/LevelBadge.vue";
import LevelBar from "../components/LevelBar.vue";
import MedalIcon from "../components/MedalIcon.vue";
import RefLinks from "../components/RefLinks.vue";
import RichText from "../components/RichText.vue";
import RuleLink from "../components/RuleLink.vue";
import UnassessedNote from "../components/UnassessedNote.vue";
import WhyFirst from "../components/WhyFirst.vue";
import { rubricTitle } from "../lib/assessments";
import { levelOrder, splitUnassessed, tallyLevels, unrunIn } from "../lib/bars";
import { basisCounts, basisOf } from "../lib/basis";
import { levelName, nextLevel } from "../lib/campaigns";
import { enc } from "../lib/href";
import { kindCount, kindTitle } from "../lib/kinds";
import { ONLY_LEVEL, fill, scoredNothing } from "../lib/levels";
import { useGrown } from "../lib/motion";
import { isTop, shortId } from "../lib/rings";
import { trackPath, type Route } from "../lib/routes";
import { floorOf, isComparative, ruleTitle } from "../lib/rules";
import { blockers, isFailing, isHidden, isPassing } from "../lib/status";
import type { Summary } from "../lib/summary";
import { trackTitle, unassessedIn } from "../lib/tracks";
import { fmt, plural } from "../lib/words";
import type { ReportData, Score } from "../types";
import ScorecardEntityGroup from "./ScorecardEntityGroup.vue";
import ScorecardEntityRow from "./ScorecardEntityRow.vue";
import FederalStandards from "./FederalStandards.vue";
import { useHistoryOutlet } from "../lib/history";

const props = defineProps<{
  data: ReportData; summary: Summary; route: Route; active: string; catalogId?: string;
  /** Set where the page already says what the scorecard is and why (the scorecard's entity page), so it isn't repeated. */
  described?: boolean;
}>();
const history = useHistoryOutlet();
const D = computed(() => props.data);
const sc = computed(() => props.data.scorecards[props.active]);
const rows = computed(() => Object.entries(props.data.scores[props.active] || {}));
const order = computed(() => levelOrder(sc.value.levels));
const parts = computed(() => tallyLevels(rows.value, order.value));
const scored = computed(() => rows.value.filter(pair => pair[1].level !== "skipped"));
const counts = computed(() => basisCounts(sc.value.rules));
const onlyBasis = computed(() => {
  const c = counts.value;
  return c.measured + c.judged > 0 && !(c.measured && c.judged);
});
const reduced = () => matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth";
function go(target: HTMLElement | undefined) {
  if (!target) return;
  target.scrollIntoView({ block: "start", behavior: reduced() });
  target.focus({ preventScroll: true });
}

// How far off an entity is: the measures of the rules it fails (lines over a limit, findings).
const offBy = (r: Score) => Object.keys(r.rules || {}).reduce((n, rule) => {
  const v = (r.measures || {})[rule];
  return n + (isFailing(r.rules[rule]) && typeof v === "number" ? v : 0);
}, 0);

// Filters and the list. The list redraws as a fresh list, so rows opened before start closed again.
const levelFilter = ref("all");
const outcomeFilter = ref("all");
const ruleFilter = ref<string | null>(null);
const search = ref("");
const limit = ref(12);
const generation = ref(0);
const draftFilters = inject(standardFilters,undefined);
function keepInUrl() {
  const qs = new URLSearchParams();
  for (const [key,value] of Object.entries(props.route.query ?? {})) {
    if (value !== undefined && !["level","outcome","rule","q"].includes(key)) qs.set(key,value);
  }
  if (levelFilter.value !== "all") qs.set("level", levelFilter.value === "skipped" ? "not-in-scope" : levelFilter.value);
  if (outcomeFilter.value !== "all") qs.set("outcome", outcomeFilter.value);
  if (ruleFilter.value) qs.set("rule", ruleFilter.value);
  if (search.value) qs.set("q", search.value);
  if (draftFilters) draftFilters.value = Object.fromEntries(qs);
  const tail = qs.toString();
  if (!tail && currentRoute().indexOf("?") < 0) return;
  replaceRoute("scorecard/" + enc(props.active) + (tail ? "?" + tail : ""));
}
function draw() {
  keepInUrl();
  generation.value++;
}
watch(() => props.route, route => {
  const query = route.query || {};
  levelFilter.value = query.level === "not-in-scope" || query.level === "skipped" ? "skipped" : query.level && order.value.indexOf(query.level) >= 0 ? query.level : "all";
  outcomeFilter.value = query.outcome === "failing" || query.outcome === "passing" ? query.outcome : "all";
  ruleFilter.value = query.rule && (sc.value.rules || {})[query.rule] ? query.rule : null;
  search.value = query.q || "";
  limit.value = query.rule ? 25 : 12;
  generation.value++;
}, { immediate: true });
function clearFilters() {
  levelFilter.value = "all";
  outcomeFilter.value = "all";
  ruleFilter.value = null;
  search.value = "";
  draw();
}
const segs = computed(() => [
  {
    label: "Level",
    current: levelFilter.value,
    set: (v: string) => { levelFilter.value = v; },
    options: [{ label: "All levels", value: "all" }].concat(order.value.filter(l => parts.value.some(p => p.level === l)).map(l => ({ label: l === "skipped" ? (scoredNothing(props.data, props.active) ? "without results" : "not in scope") : l, value: l }))),
  },
  {
    label: "Outcome",
    current: outcomeFilter.value,
    set: (v: string) => { outcomeFilter.value = v; },
    options: [{ label: "All outcomes", value: "all" }, { label: "Failing", value: "failing" }, { label: "Passing", value: "passing" }],
  },
]);

type Item = { group: false; pair: [string, Score] } | { group: true; members: [string, Score][]; worst: string };
const list = computed(() => {
  const q = search.value.toLowerCase();
  const lf = levelFilter.value;
  const of = outcomeFilter.value;
  const rf = ruleFilter.value;
  const shown = rows.value
    .filter(pair => pair[1].level !== "skipped" || lf === "skipped")
    .filter(pair => lf === "all" || pair[1].level === lf)
    .filter(pair => !q || pair[0].toLowerCase().indexOf(q) >= 0 || Object.keys(pair[1].rules || {}).some(rn => rn.toLowerCase().indexOf(q) >= 0))
    .filter(pair => {
      if (!rf) return true;
      const o = (pair[1].rules || {})[rf];
      return isFailing(o) || o === "unknown";
    })
    .filter(pair => {
      if (of === "all") return true;
      const outs = Object.values(pair[1].rules || {});
      return of === "failing" ? outs.some(isFailing) : outs.every(o => isPassing(o) || o === "skipped");
    })
    .sort((a, b) => order.value.indexOf(a[1].level) - order.value.indexOf(b[1].level) || offBy(b[1]) - offBy(a[1]) || a[0].localeCompare(b[0]));
  const sized = shown.some(pair => offBy(pair[1]) > 0);
  const outOfScope = rows.value.filter(pair => pair[1].level === "skipped").length;
  const count = plural(shown.length, "entity", "entities") + (of === "failing" ? " failing a rule" : of === "passing" ? " passing every rule" : "") + (outOfScope && lf === "all" && of === "all" && !rf && !q ? " in scope, of " + (sc.value.trait ? plural(rows.value.length, "entity", "entities") : kindCount(D.value, sc.value.kind, rows.value.length)) : "") + ", lowest level first" + (sized ? ", then furthest off" : "");
  const facts = (pair: [string, Score]) => {
    const r = pair[1];
    const outs = Object.entries(r.rules || {});
    const next = nextLevel(sc.value, r.level);
    const need = next ? blockers(sc.value, r, next) : [];
    return [r.level, unassessedIn(D.value, props.active, pair[0]) ? 1 : 0, unrunIn(sc.value, r).length, need.join(","), outs.filter(ro => isFailing(ro[1])).length, outs.filter(ro => isPassing(ro[1])).length, outs.length].join("|");
  };
  // The furthest-off member of a group (members are sorted that way), with the evidence that sizes it.
  const worstOf = (g: [string, Score][]) => {
    const r = g[0][1];
    if (!(offBy(r) > 0)) return "";
    const rule = Object.keys(r.rules || {}).find(n => isFailing(r.rules[n]) && typeof (r.measures || {})[n] === "number");
    const ev = rule && (r.evidence || {})[rule];
    return shortId(g[0][0]) + (ev ? ", " + String(Array.isArray(ev) ? ev[0] : ev).split("\n")[0] : "");
  };
  const groups: [string, Score][][] = [];
  const byFacts = new Map<string, [string, Score][]>();
  for (const pair of shown) {
    const key = facts(pair);
    let g = byFacts.get(key);
    if (!g) {
      g = [];
      byFacts.set(key, g);
      groups.push(g);
    }
    g.push(pair);
  }
  const items: Item[] = [];
  let rowsShown = 0;
  let entsShown = 0;
  for (const g of groups) {
    if (rowsShown >= limit.value) break;
    if (g.length < 3) {
      for (const pair of g) {
        if (rowsShown >= limit.value) break;
        items.push({ group: false, pair });
        rowsShown++;
        entsShown++;
      }
      continue;
    }
    rowsShown++;
    entsShown += g.length;
    items.push({ group: true, members: g, worst: worstOf(g) });
  }
  return { shown: shown.length, count, items, rest: shown.length - entsShown };
});

// What holds it: the unrun checks, the provisional levels and the most common recorded blocker.
const failCounts = computed(() => {
  const fails: Record<string, number> = {};
  const unrun: Record<string, number> = {};
  let provisional = 0;
  let hidden = 0;
  for (const pair of scored.value) {
    // A scored entity with its level kept but no rules is one whose rule results this reader
    // may not see (details redacted upstream; same marker EntityScores reads). Its outcomes are
    // unknown to us, so it must not be silently counted as passing — surface it instead.
    if (isHidden(pair[1])) { hidden++; continue; }
    for (const [rule, o] of Object.entries(pair[1].rules || {})) {
      if (isFailing(o)) fails[rule] = (fails[rule] || 0) + 1;
      else if (o === "unknown") unrun[rule] = (unrun[rule] || 0) + 1;
    }
    if (unrunIn(sc.value, pair[1]).length) provisional++;
  }
  return { fails, unrun, unrunNames: Object.keys(unrun).sort(), provisional, hidden };
});
// The rule that holds the most entities at the lowest occupied level below the top.
const lever = computed(() => {
  const low = order.value.find(l => l !== "skipped" && nextLevel(sc.value, l) && parts.value.some(p => p.level === l));
  if (!low) return null;
  const held: Record<string, number> = {};
  const up = nextLevel(sc.value, low) as string;
  for (const pair of scored.value) {
    if (pair[1].level !== low) continue;
    for (const n of blockers(sc.value, pair[1], up)) held[n] = (held[n] || 0) + 1;
  }
  const best = Object.entries(held).sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))[0];
  if (!best) return null;
  const close = scored.value.filter(([,score]) => {
    if (score.level !== low) return false;
    const missing = blockers(sc.value, score, up);
    return missing.length === 1 && missing[0] === best[0];
  }).length;
  return { rule: best[0], n: best[1], low, up, close };
});
const unassessedShown = computed(() => {
  const scores = props.data.scores[props.active] || {};
  return ((props.data.unassessed || {})[props.active] || []).filter(id => (scores[id] || {}).level !== "skipped").length > 0;
});
const standNotes = computed(() => unassessedShown.value || failCounts.value.provisional > 0 || failCounts.value.hidden > 0 || !!lever.value);
const topFails = computed(() => Object.entries(failCounts.value.fails).sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).slice(0, 5).map(([rule, n]) => ({
  rule, n, level: ((sc.value.rules || {})[rule] || {}).level, fix: ((sc.value.rules || {})[rule] || {}).fix || "",
  share: Math.round((n / scored.value.length) * 100),
})));
const grown = useGrown();
const hStand = ref<HTMLElement>();
const hFail = ref<HTMLElement>();
const hNeeds = ref<HTMLElement>();
const hList = ref<HTMLElement>();
const filters = ref<HTMLElement>();
async function showFailing(rule: string) {
  search.value = "";
  levelFilter.value = "all";
  if (outcomeFilter.value === "passing") outcomeFilter.value = "all";
  ruleFilter.value = rule;
  limit.value = 25;
  draw();
  await nextTick();
  filters.value?.scrollIntoView({ block: "start", behavior: reduced() });
  const chip = filters.value?.querySelector<HTMLElement>(".chip-filter");
  if (chip) chip.focus({ preventScroll: true });
}

const needs = computed(() => (sc.value.levels || []).map(l => {
  const names = Object.keys(sc.value.rules || {}).filter(n => sc.value.rules[n].level === l).sort();
  const bases = names.map((n): "measured" | "judged" => basisOf(sc.value.rules[n]));
  const shared = bases.length && bases.every(b => b === bases[0]) ? bases[0] : null;
  return { level: l, names, shared };
}));
// Reasons are clamped to three lines so the levels read side by side; the full text stays in the
// accessibility tree and one toggle opens them all.
const needsOpen = ref(false);

const owner = computed(() => sc.value.owner ? sc.value.owner.replace(/^group:/, "") : "");
const roleHere = computed(() => isComparative(props.data, props.active) ? null : scorecardRole(sc.value));
const floorHere = computed(() => floorOf(props.data, props.active));
const topHere = computed(() => order.value.filter(l => l !== "skipped" && l !== "none").pop());
const atTop = computed(() => scored.value.filter(pair => pair[1].level === topHere.value).length);
const split = computed(() => splitUnassessed(props.data, props.active, parts.value));
const cardSource = computed(() => props.data.entitySources?.[props.active]?.source ?? "local");
const subjectRubrics = computed(() => Object.entries(props.data.rubrics ?? {}).filter(([id, rubric]) =>
  targetKinds(sc.value).includes(rubric.kind) && (props.data.entitySources?.[id]?.source ?? "local") === cardSource.value));
const whyLong = computed(() => String(sc.value.rationale || "").length > 260);
const whyOpen = ref(false);

// On a catalog route, the jump bar also leads to how this scorecard is evaluated, or its catalog details.
const catalogJump = computed(() => {
  const id = props.catalogId;
  if (!id || props.described) return null;
  const evaluated = Object.keys(props.data.scorecards).some(name => props.data.scores[name]?.[id]);
  return { text: evaluated ? "How this scorecard is evaluated" : "Catalog details", target: evaluated ? ".report-catalog-scores h2" : ".report-catalog-details h2" };
});
function toCatalog(event: MouseEvent, target: string) {
  const button = event.currentTarget as HTMLButtonElement;
  const heading = button.closest(".view")?.querySelector<HTMLElement>(target);
  if (!heading) return;
  heading.tabIndex = -1;
  heading.scrollIntoView({ block: "start", behavior: reduced() });
  heading.focus({ preventScroll: true });
}
</script>

<template>
  <nav class="jumpbar" aria-label="On this page">
    <span class="sub">On this page:</span>
    <button v-if="standNotes" class="link" @click="go(hStand)">What holds it</button>
    <button class="link" @click="go(hFail)">{{ scored.length ? "Failures" : "Results" }}</button>
    <!-- A scorecard's entity page offers this jump in its header. -->
    <button v-if="!described" class="link" @click="go(hList)">{{ "Filter entities (" + fmt(scored.length) + ")" }}</button>
    <button class="link" @click="go(hNeeds)">What each level needs</button>
    <button v-if="catalogJump" type="button" class="link" @click="toCatalog($event, catalogJump.target)">{{ catalogJump.text }}</button>
  </nav>
  <FederalStandards :data="data" :card="active" />
  <div class="sc-status">
    <MedalIcon :level="floorHere || (scored.length ? 'none' : 'not scored')" :size="44" />
    <div class="sc-status-b">
      <div class="sc-status-t">
        <span class="sub">{{ scored.length ? "Lowest level " : "" }}</span>
        <FloorPill v-if="floorHere" :data="data" :name="active" />
        <b v-else>{{ scored.length ? "not scored" : (parts.length ? "No results yet" : "No entities collected yet") }}</b>
        <span v-if="floorHere && isTop(data, active, floorHere) && !ONLY_LEVEL.has(floorHere)" class="topmark">{{ " ✓ top level" }}</span>
        <span v-if="topHere && scored.length" class="sep" aria-hidden="true">·</span>
        <span v-if="topHere && scored.length" class="fact">{{ fmt(atTop) + " of " + fmt(scored.length) + " at the top level (" + levelName(topHere) + ")" }}</span>
        <span v-if="lever" class="sep" aria-hidden="true">·</span>
        <span v-if="lever" class="fact">most common blocker: <button class="link" @click="go(hStand)">{{ ruleTitle(active, lever.rule) }}</button></span>
      </div>
      <LevelBar :parts="split" cls="lg" />
      <div class="legend">
        <span v-for="(p, i) in parts" :key="i">
          <template v-if="p.level === 'skipped'"><b>{{ fmt(p.n) }}</b>{{ scoredNothing(data, active) ? " without results. Its source may have delivered nothing yet, or none is in scope" : " not in scope" }}</template>
          <template v-else-if="p.level === 'unscored'"><span class="dot unscored"></span><b>{{ fmt(p.n) }}</b>{{ " not scored" }}</template>
          <template v-else><span :class="'dot' + (p.hollow ? ' hatch' : p.unrun ? ' dots' : '')"
            :style="p.hollow || p.unrun ? { '--seg': fill(p.level) } : { background: fill(p.level) }"></span><b>{{ fmt(p.n) }}</b>{{ " " + p.level + (p.hollow ? " not assessed" : p.unrun ? " ◌ provisional" : "") }}</template>
        </span>
        <span v-if="split.some(p => p.hollow)"><span class="dot hatch" :style="{ '--seg': fill('bronze') }"></span>hatched: not assessed</span>
        <span v-if="split.some(p => p.unrun)"><span class="dot dots" :style="{ '--seg': fill('silver') }"></span>{{ sc.trait ? "◌ dotted: provisional, unknown outcomes" : "◌ dotted: provisional, checks not run" }}</span>
      </div>
    </div>
  </div>
  <component :is="history" v-if="history && scored.length" :scorecard="active" :levels="['none', ...(sc.levels || [])].map(level => ({ level, color: fill(level) }))" />
  <p v-if="!described" class="lede"><RichText :text="sc.description" :data="data" :self="active" /></p>
  <div v-if="subjectRubrics.length" class="sub">Assessments for this kind: <span v-for="([id, rubric], i) in subjectRubrics" :key="id">{{ i ? ", " : "" }}<a :href="hrefTo('rubric/' + enc(id))">{{ rubricTitle(rubric.name) }}</a></span></div>
  <div v-if="!described && (sc.rationale || (sc.links || []).length)" class="rationale">
    <b>Why this scorecard</b>
    <div v-if="sc.rationale" :class="['why-text', whyLong && !whyOpen ? 'clamped' : '']"><RichText :text="sc.rationale" :data="data" :self="active" /></div>
    <button v-if="whyLong" class="link why-more" :aria-expanded="whyOpen ? 'true' : 'false'" @click="whyOpen = !whyOpen">{{ whyOpen ? "Show less" : "Read the full why" }}</button>
    <RefLinks :links="sc.links" />
  </div>
  <div class="sub"><RoleMark v-if="roleHere" :role="roleHere" />{{ (roleHere ? " " : "") + (sc.trait ? "Rates entities implementing " + sc.trait + " (" + targetKinds(sc).map(k => kindTitle(data, k)).join(", ") + ")" : "Rates every " + kindTitle(data, sc.kind).replace(/^[A-Z](?=[a-z]|$)/, c => c.toLowerCase())) + (owner ? " · owned by " + owner : "") }}<span
    v-if="sc.track">{{ " · track " }}<a :href="hrefTo(trackPath(data, sc.track))">{{ trackTitle(data, sc.track) }}</a></span><BasisInline :counts="counts" /></div>
  <p v-if="roleHere === 'meta'" class="sub">Gold means well-formed, not that the work passed.</p>
  <p v-else-if="roleHere === 'standard'" class="sub">The level is about that work.</p>
  <div v-if="isComparative(data, active)" class="callout"><span>This scorecard compares products rather than levelling them. <a :href="hrefTo('compare/' + enc(active))">See how they stand →</a></span></div>
  <BasisKey v-if="!onlyBasis" :counts="counts" />
  <h3 v-if="standNotes" ref="hStand" tabindex="-1">What holds it where it is</h3>
  <UnassessedNote :data="data" :card="active" :scored="scored.length" />
  <p v-if="failCounts.provisional" class="sub" style="margin:6px 0 0"><b class="provisional">Provisional: </b>{{ plural(failCounts.provisional, "entity's level rests", "entities' levels rest") + (sc.trait ? " on checks with unknown outcomes" : " on checks not run in this build") + " (drawn dotted in the bar above and the list below). " }}<span>They hold only if those checks pass.</span></p>
  <div v-if="lever" style="margin-top:12px">
    <div class="next" style="margin:0 0 10px"><b>Most common blocker</b><br><RuleLink :card="active" :rule="lever.rule" />{{ " " }}<BasisBadge :basis="basisOf((sc.rules || {})[lever.rule])" />{{ " is required for " + lever.up + " and blocks " + plural(lever.n, "record") + " at " + lever.low + ". " }}<RichText
      :text="((sc.rules || {})[lever.rule] || {}).fix" /><span class="close-note"><br>{{ lever.n === 1 ? (lever.close ? "This is the only recorded blocker." : "Other blockers remain.") : "This is the only recorded blocker for " + lever.close + " of those " + lever.n + " records." }}</span></div>
  </div>
  <h3 ref="hFail" tabindex="-1">{{ scored.length ? "Most common failures, at any level" : "Nothing has failed or passed" }}</h3>
  <p v-if="rows.length" class="sub" style="margin:0 0 6px">Each bar is the share of entities failing the rule; the pill beside it names the level the rule is needed for.</p>
  <div v-if="topFails.length" class="fails">
    <button v-for="f in topFails" :key="f.rule" class="fail-row" :title="f.fix" @click="showFailing(f.rule)"><span class="rn"><span>{{ ruleTitle(active, f.rule) }}</span><BasisBadge :basis="basisOf((sc.rules || {})[f.rule])" in-control /><LevelBadge
      v-if="f.level" :level="f.level" /><span v-if="lever && f.rule === lever.rule" class="pill" title="Most common recorded blocker at the lowest occupied level">fix first</span></span><span class="bar xs"><span
      :style="{ flexGrow: grown ? f.share : 0, background: 'var(--fail)' }"></span><span :style="'flex-grow:' + (100 - f.share) + ';background:transparent'"></span></span><span class="fc">{{ f.n + " of " + scored.length }}<span class="sr"> fail it. Show them.</span></span></button>
  </div>
  <p v-else-if="!scored.length" class="empty">No entity is scored yet, so no rule has failed or passed.</p>
  <p v-else-if="sc.trait && failCounts.unrunNames.length" class="empty">No failures observed. Some outcomes are unknown.</p>
  <p v-else class="empty good">{{ failCounts.unrunNames.length ? "✓ No rule fails on any entity; some checks were not run." : "✓ No rule fails on any entity." }}</p>
  <p v-if="failCounts.unrunNames.length" class="sub unrun-note"><b class="provisional">{{ sc.trait ? "Unknown outcomes: " : "Not run in this build: " }}</b><span v-for="(n, i) in failCounts.unrunNames" :key="n" class="nr">{{ i ? ", " : "" }}<RuleLink :card="active" :rule="n" />{{ " " }}<BasisBadge
    :basis="basisOf((sc.rules || {})[n])" mini="tip" />{{ " (" + failCounts.unrun[n] + " of " + scored.length + ")" }}</span>{{ sc.trait ? ". Open the entity to check the available evidence." : ". A check that was not run is neither a pass nor a failure, so it is left out of the bars above and of which rule to fix first. Levels that need one are provisional: they hold only if it passes." }}</p>
  <p v-if="failCounts.hidden" class="sub hidden-note"><b class="provisional">Not shown to you: </b>{{ failCounts.hidden + " of " + scored.length + (failCounts.hidden === 1 ? " entity is on a team" : " entities are on teams") + " whose rule results you may not see. Their outcomes are left out of the counts above, so a rule's real failure count may be higher than shown." }}</p>
  <h3 ref="hList" tabindex="-1" data-jump="entities">Entities</h3>
  <div v-if="rows.length" ref="filters" class="filters">
    <div v-for="s in segs" :key="s.label" class="seg" role="group" :aria-label="s.label"><button v-for="o in s.options" :key="o.value" :aria-pressed="s.current === o.value" @click="s.set(o.value); draw()">{{ o.label }}</button></div>
    <button v-if="ruleFilter" class="chip-filter" :aria-label="'Remove filter: not passing ' + ruleFilter" @click="ruleFilter = null; draw()">Not passing <b>{{ ruleFilter }}</b><span aria-hidden="true"> ×</span></button>
  </div>
  <input v-if="rows.length" v-model="search" type="search" placeholder="Filter by entity or rule…" aria-label="Filter entities" @input="draw">
  <div>
    <template v-for="gen in [generation]" :key="gen">
      <div v-if="!rows.length" class="empty">{{ (sc.trait ? "No entities implementing " + targetTitle(data, sc) + " have been collected yet." : "No " + kindTitle(data, sc.kind).toLowerCase() + " has been collected yet.") + " Run " }}<code>seikika doctor</code> to see whether a connector for it is listed under <code>connectors:</code> in the portal's <code>seikika.yaml</code> and installed, then <code>seikika report</code> again.</div>
      <template v-else-if="!list.shown">
        <div class="empty">No entities match these filters.</div>
        <button class="link" @click="clearFilters">Clear filters</button>
      </template>
      <template v-else>
        <div class="sub" style="margin:6px 0">{{ list.count }}</div>
        <template v-for="item in list.items" :key="item.group ? 'g:' + item.members[0][0] : item.pair[0]">
          <ScorecardEntityGroup v-if="item.group" :data="data" :active="active" :members="item.members" :worst="item.worst" />
          <ScorecardEntityRow v-else :id="item.pair[0]" :data="data" :active="active" :score="item.pair[1]" />
        </template>
        <div v-if="list.rest > 0" class="more"><button class="link" @click="limit = Infinity; draw()">{{ "Show all " + fmt(list.shown) + " (" + fmt(list.rest) + " more)" }}</button></div>
      </template>
    </template>
  </div>
  <h3 ref="hNeeds" tabindex="-1">What each level needs (each level also needs the ones below)</h3>
  <button class="link need-toggle" :aria-expanded="needsOpen ? 'true' : 'false'" @click="needsOpen = !needsOpen">{{ needsOpen ? "Show shorter reasons" : "Show full reasons, with thresholds and sources" }}</button>
  <div :class="['levels-need', needsOpen ? '' : 'clamped']">
    <div v-for="nd in needs" :key="nd.level" class="need">
      <div class="need-head"><LevelBadge :level="nd.level" /><span v-if="nd.shared" class="need-basis">{{ nd.names.length > 1 ? "All " + nd.names.length + " rules" : "1 rule" }}<BasisBadge :basis="nd.shared" mini="tip" /></span></div>
      <ul v-if="nd.names.length">
        <li v-for="n in nd.names" :key="n"><span style="display:inline-flex;flex-wrap:wrap;gap:4px 6px;align-items:center"><b><RuleLink :card="active" :rule="n" shown /></b><BasisBadge v-if="!nd.shared" :basis="basisOf(sc.rules[n])" mini="tip" /></span><WhyFirst
          v-if="sc.rules[n].rationale || sc.rules[n].fix" :text="(sc.rules[n].rationale || sc.rules[n].fix) as string" /><RefLinks :links="sc.rules[n].links" /></li>
      </ul>
      <div v-else class="sub">No rules at this level.</div>
    </div>
  </div>
</template>
