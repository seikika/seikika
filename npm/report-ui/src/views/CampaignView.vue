<script setup lang="ts">
/**
 * Find the outstanding work needed to reach a particular goal.
 * @pageId campaign
 * @audience owner
 * @task close-gap
 * @alternative campaigns - The campaign list compares many goals.
 */
/**
 * One campaign: its goal, progress since the baseline, milestones and the entities not meeting it yet,
 * furthest first, with the rule that blocks most of them (`campaign/<name>`). The list is `campaigns`.
 */
import { hrefTo } from "../lib/nav";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import { campaignRole, hasBothRoles } from "../lib/roles";
import { computed } from "vue";
import BasisBadge from "../components/BasisBadge.vue";
import KpiBar from "../components/KpiBar.vue";
import GoalBar from "../components/GoalBar.vue";
import LevelBadge from "../components/LevelBadge.vue";
import RichText from "../components/RichText.vue";
import RuleLink from "../components/RuleLink.vue";
import { basisOf } from "../lib/basis";
import { finish } from "../lib/portfolio";
import { campaignState, includeProgress } from "../lib/campaigns";
import { gapText } from "../lib/compare";
import { entitySource } from "../lib/federation";
import { enc } from "../lib/href";
import { kindCount } from "../lib/kinds";
import { useGrown } from "../lib/motion";
import { shortId, title } from "../lib/rings";
import { trackPath, type Route } from "../lib/routes";
import { blockers, daysLeft } from "../lib/status";
import type { Summary } from "../lib/summary";
import { fmt, plural } from "../lib/words";
import type { Campaign, ReportData, RuleDef } from "../types";
import CampaignGapRow from "./CampaignGapRow.vue";
import { useHistoryOutlet } from "../lib/history";

const props = defineProps<{ data: ReportData; summary: Summary; route: Route }>();
const grown = useGrown();
const history = useHistoryOutlet();
const ATLEAST = /^(.+?):atLeast (\S+) \((\S+)\)$/;
const ONE_RULE = /^(.+?):rule (.+) \((\S+)\)$/;

const selected = computed(() => props.route.name as string);
const role = computed(() => campaignRole(props.data, selected.value));
const listHref = computed(() => hrefTo("campaigns" + (role.value === "meta" && hasBothRoles(props.data) ? "?role=meta" : "")));

// How far the campaign has come since the start the baseline saved; without one, the bar is only where it stands.
function since(c: Campaign) {
  const s = c.sinceStart;
  if (!s) return null;
  const keys = ([["entitiesShort", "entities short"], ["measure", "total shortfall"]] as const).filter(k => s[k[0]]);
  const lead = "Since the start" + (s.recorded ? ", " + s.recorded : "") + ": ";
  // "0% of the way" on the day the baseline is saved reads as a stalled campaign.
  if (keys.length > 0 && keys.every(k => s[k[0]]!.from === s[k[0]]!.now))
    return { lead, text: "no change yet (" + keys.map(k => k[1] + " " + fmt(s[k[0]]!.now)).join("; ") + "). Progress appears here once a later build moves these numbers." };
  const parts = keys.map(k => {
    const x = s[k[0]]!;
    return k[1] + " " + fmt(x.from) + " → " + fmt(x.now) + (x.percentDone != null ? " (" + x.percentDone + "% of the way)" : "");
  });
  return { lead, text: (parts.join("; ") || "nothing to compare yet") + "." };
}

const view = computed(() => {
  const D = props.data;
  const all = D.campaigns || {};
  const c = all[selected.value];
  const state = campaignState(c);
  const pct = c.percent == null ? 0 : c.percent;
  const target = c.targetPercent == null ? 100 : c.targetPercent;
  const days = daysLeft(c.end);
  const each = includeProgress(D, c);
  const marks = (c.milestones || []).map(m => ({
    cls: m.met ? "met" : undefined,
    left: m.targetPercent + "%",
    title: "Milestone “" + m.name + "”: " + m.targetPercent + "% of entities meeting the campaign" + (m.met ? ", reached" : ", not reached yet"),
    text: (m.met ? "✓ " : "") + m.name + " " + m.targetPercent + "%" + (m.met ? " reached" : ""),
  }));
  // The header already draws the percentage; a second bar earns its place only to carry milestones.
  const markCount = marks.length + (target < 100 ? 1 : 0);
  const track = c.track && D.tracks && D.tracks[c.track] ? D.tracks[c.track].title || c.track : c.track;
  return {
    c, plan: finish(c), state, pct, target, days, each, marks, markCount, track,
    heading: c.title || selected.value,
    owner: c.owner ? " · owned by " + c.owner.replace(/^group:/, "") : "",
    meetLine: " entities meet the goal · target " + target + "%" + (c.end ? " by " + c.end : "") + (days != null && days >= 0 ? " (" + plural(days, "day") + " left)" : "") + ". The bar turns green once it reaches the target.",
    since: since(c),
  };
});

// A campaign whose scorecards rate different kinds: each scorecard against the target on its own.
const open = computed(() => {
  const D = props.data;
  const { c, target, days } = view.value;
  const kinds = (c.includes || []).map(i => ((D.scorecards || {})[i.scorecard] || {}).kind);
  return {
    lead: "The scorecards in this campaign rate different things, so each is measured against the target of " + target + "% on its own" + (c.end ? ", by " + c.end + (days != null && days >= 0 ? " (" + plural(days, "day") + " left)" : "") : "") + ".",
    rows: view.value.each.map(p => {
      const kind = ((D.scorecards || {})[p.name] || {}).kind;
      const evPct = p.rated ? Math.floor((100 * (p.rated - p.below - p.hollow)) / p.rated) : 0;
      return {
        p, evPct,
        label: p.pct + "% at " + p.goal + " or above" + (p.hollow ? ", " + evPct + "% on an agent's assessment" : "") + "; target " + target + "%",
        text: p.rated ? (p.hollow ? evPct + "% at " + p.goal + " or above on an agent's assessment; " + p.pct + "% counting those not assessed yet" : p.pct + "% at " + p.goal + " or above") + " · " + (p.met ? "✓ at target" : fmt(p.below) + " of " + (kind ? kindCount(D, kind, p.rated) : fmt(p.rated)) + " to lift") : p.known ? "No entities scored yet" : "Scorecard unavailable",
      };
    }),
    why: "A campaign's scope is the entities rated by every scorecard it includes, and no entity is rated by all of these" + (kinds.length > 1 && kinds.some(k => k !== kinds[0]) ? " (they rate " + kinds.filter(Boolean).join(" and ") + ")" : "") + ". Include scorecards that rate the same kind to give it one.",
  };
});

// The entities not meeting the goal, furthest off first, with the rule that blocks most of them.
const gaps = computed(() => {
  const D = props.data;
  const c = view.value.c;
  const size: Record<string, number> = {};
  const list = Object.entries(c.entities || {}).filter(pair => !pair[1].meeting).sort((a, b) => a[0].localeCompare(b[0]));
  if (view.value.state === "empty" || !list.length) return { list, size, lever: null, rows: [] };
  const needCounts: Record<string, number> = {};
  const needFix: Record<string, { rule: string; sc: string; def: Partial<RuleDef> }> = {};
  for (const [id, entity] of list) {
    for (const g of entity.gaps || []) {
      const m = ATLEAST.exec(g);
      const gsc = m && (D.scorecards || {})[m[1]];
      const score = m && ((D.scores || {})[m[1]] || {})[id];
      if (m && gsc && score)
        for (const r of blockers(gsc, score, m[2])) {
          const key = JSON.stringify([m[1], r]);
          needCounts[key] = (needCounts[key] || 0) + 1;
          needFix[key] = { rule: r, sc: m[1], def: (gsc.rules || {})[r] || {} };
        }
    }
  }
  const common = Object.entries(needCounts).sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))[0];
  // How far off each entity is, from its blocking rules' measures and evidence, so the furthest lead.
  const said: Record<string, string> = {};
  for (const [id, entity] of list) {
    for (const g of entity.gaps || []) {
      const m = ATLEAST.exec(g);
      const one = !m && ONE_RULE.exec(g);
      const on = m || one;
      const gsc = on && (D.scorecards || {})[on[1]];
      const score = on && ((D.scores || {})[on[1]] || {})[id];
      if (gsc && score)
        for (const r of m ? blockers(gsc, score, m[2]) : [(one as RegExpExecArray)[2]]) {
          const v = (score.measures || {})[r];
          if (typeof v === "number") size[id] = (size[id] || 0) + v;
          const ev = (score.evidence || {})[r];
          if (!said[id] && ev) said[id] = String(Array.isArray(ev) ? ev[0] : ev).split("\n")[0];
        }
    }
  }
  if (Object.keys(size).length) list.sort((a, b) => (size[b[0]] || 0) - (size[a[0]] || 0) || a[0].localeCompare(b[0]));
  const rows = list.map(([id, entity]) => {
    const bases: Record<string, boolean> = {};
    for (const g of entity.gaps || []) {
      const m = ATLEAST.exec(g);
      const gsc = m && (D.scorecards || {})[m[1]];
      const score = m && ((D.scores || {})[m[1]] || {})[id];
      if (m && gsc && score) for (const r of blockers(gsc, score, m[2])) bases[basisOf((gsc.rules || {})[r] || {})] = true;
    }
    return {
      id,
      name: String(D.entityOverview?.[id]?.title ?? shortId(id)),
      source: entitySource(D, id) || id,
      bases: Object.keys(bases).sort() as ("measured" | "judged")[],
      text: (entity.gaps || []).map(g => gapText(D, g, id)).join("; "),
      found: said[id] || null,
    };
  });
  const lever = common ? {
    card: needFix[common[0]].sc,
    rule: needFix[common[0]].rule,
    def: needFix[common[0]].def,
    basis: basisOf(needFix[common[0]].def) as "measured" | "judged",
    blocks: " blocks " + common[1] + " of " + list.length + (list.length === 1 ? " entity" : " entities") + ". ",
  } : null;
  return { list, size, lever, rows };
});

const heading3 = computed(() => view.value.state === "empty" ? "Progress" : "Not meeting yet" + (gaps.value.list.length ? " (" + gaps.value.list.length + ")" : "") + (Object.keys(gaps.value.size).length ? ", furthest first" : ""));
</script>

<template>
  <div :class="data.sources ? 'federated-campaign' : undefined">
    <section data-focus="" :class="{ 'sk-meta-surface': role === 'meta' }">
      <nav class="crumb" aria-label="Breadcrumb"><a :href="listHref">{{ role === "meta" && hasBothRoles(data) ? "Meta-standard campaigns" : "Campaigns" }}</a>{{ " / " + view.heading }}</nav>
      <div class="ehead">
        <div><h2 tabindex="-1">{{ view.heading }}</h2><div class="sub"><RoleMark v-if="role === 'meta'" role="meta" />{{ view.c.status || "" }}<span v-if="view.track">{{ " · track " }}<a :href="hrefTo(trackPath(data, view.c.track))">{{ view.track }}</a></span>{{ view.owner }}</div></div>
        <GoalBar :state="view.state" :pct="view.pct" :target="view.target" big :each="view.each" />
      </div>
      <p v-if="view.c.description" class="lede"><RichText :text="view.c.description" /></p>
      <template v-if="view.state !== 'empty'">
        <p style="margin:8px 0 6px"><b>{{ (view.c.meeting || 0) + " of " + (view.c.inScope || 0) }}</b>{{ view.meetLine }}</p>
        <p v-if="view.plan" class="completion">
          <strong>{{ view.plan.needed ? view.plan.needed + ' more needed' : 'Target reached' }}</strong>
          · {{ view.plan.required }} required at current scope · {{ view.plan.total - view.plan.met }} below goal
          <span v-if="!view.plan.complete"> · Individual results incomplete</span>
        </p>
        <p v-if="!view.since && !history" class="sub" style="margin:0 0 6px">This report was built without a baseline (seikika report --baseline &lt;file&gt;), so the bar shows where the campaign stands today, not how far it has come since its starting point.</p>
        <p v-else-if="view.since" class="sub" style="margin:0 0 6px"><b>{{ view.since.lead }}</b>{{ view.since.text }}</p>
      </template>
      <template v-if="view.state !== 'empty' && view.markCount">
        <div class="bar lg"><span :style="{ flexGrow: grown ? view.pct : 0, flexBasis: 0, background: view.state === 'on' ? 'var(--pass)' : 'var(--muted)' }"></span><span :style="{ flexGrow: Math.max(0, 100 - view.pct), background: 'transparent' }"></span></div>
        <div class="milestones"><span v-for="(m, i) in view.marks" :key="i" :class="m.cls" :style="{ left: m.left }" :title="m.title">{{ m.text }}</span><span v-if="view.target < 100" :style="{ left: view.target + '%' }">{{ "target " + view.target + "%" }}</span></div>
      </template>
      <component :is="history" v-if="history && view.state !== 'empty'" :campaign="selected" />
      <h3>Goal</h3>
      <ul style="margin:4px 0 0;padding-left:18px">
        <li v-for="(i, k) in view.c.includes || []" :key="k"><a :href="hrefTo('scorecard/' + enc(i.scorecard))">{{ title(data, i.scorecard) }}</a><span v-if="i.atLeast">{{ " at " }}<LevelBadge :level="i.atLeast" />{{ " or above" }}</span><span
          v-if="i.rules && i.rules.length">{{ i.rules.length === 1 ? ": passes " : ": passes each of " }}<span v-for="(r, j) in i.rules" :key="r">{{ j ? ", " : "" }}<RuleLink :card="i.scorecard" :rule="r" /></span></span></li>
      </ul>
      <h3>{{ heading3 }}</h3>
      <div v-if="view.state === 'empty'">
        <p class="next" style="margin:0 0 10px"><b>{{ "Progress, per scorecard. " }}</b>{{ open.lead }}</p>
        <div v-for="row in open.rows" :key="row.p.name" class="gap">
          <a :href="hrefTo('scorecard/' + enc(row.p.name))">{{ row.p.title }}</a>
          <div class="why incl">
            <KpiBar v-if="row.p.rated" :pct="row.p.pct" :label="row.label" :short="!row.p.met" :hollow-pct="row.p.pct - row.evPct" />
            <span>{{ row.text }}</span>
            <span v-if="row.p.hollow" class="unjudged-n" style="flex-basis:100%;font-size:13px"><span class="vhatch" aria-hidden="true" style="margin:0 5px 0 0"></span>{{ fmt(row.p.hollow) + " pass only because no agent has assessed them yet (hatched)" }}</span>
          </div>
        </div>
        <details class="sub" style="margin-top:8px">
          <summary style="padding:3px 0">Why each scorecard is measured on its own</summary>
          <p>{{ open.why }}</p>
        </details>
      </div>
      <p v-else-if="!gaps.list.length && (!view.plan || view.plan.met !== view.plan.total)">No remaining items published. Completion cannot be verified here.</p>
      <div v-else-if="!gaps.list.length"><div class="empty good">✓ Every in-scope entity meets the goal.</div></div>
      <div v-else>
        <div v-if="gaps.lever" class="next" style="margin:0 0 10px"><b>{{ "Biggest lever: " }}</b><RuleLink :card="gaps.lever.card" :rule="gaps.lever.rule" />{{ " " }}<BasisBadge :basis="gaps.lever.basis" />{{ gaps.lever.blocks }}<RichText
          :text="gaps.lever.def.fix || ''" /><span v-if="gaps.lever.def.rationale" class="why" style="display:block;margin-top:4px"><b>{{ "Why: " }}</b><RichText :text="gaps.lever.def.rationale" /></span></div>
        <details v-if="data.sources && gaps.list.length > 12" class="federated-campaign-findings">
          <summary>{{ "Show " + gaps.list.length + " entities below goal" }}</summary>
          <CampaignGapRow v-for="row in gaps.rows" :key="row.id" :row="row" />
        </details>
        <template v-else><CampaignGapRow v-for="row in gaps.rows" :key="row.id" :row="row" /></template>
      </div>
    </section>
  </div>
</template>
