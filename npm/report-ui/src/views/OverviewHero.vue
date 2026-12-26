<script setup lang="ts">
/**
 * The overview's status card: the repository level with the standards that hold it and the ladder they
 * stand on; with no repository level, the verdict alone; before any facts, what to run first (`hero`).
 */
import { useReading } from "../lib/workspace";
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import LevelBadge from "../components/LevelBadge.vue";
import LockIcon from "../components/LockIcon.vue";
import MedalIcon from "../components/MedalIcon.vue";
import NextMedal from "../components/NextMedal.vue";
import StuckNote from "../components/StuckNote.vue";
import { unrunIn } from "../lib/bars";
import { verifiedMover } from "../lib/campaigns";
import { enc } from "../lib/href";
import { fill, ink } from "../lib/levels";
import { isTop, shortId, title } from "../lib/rings";
import { isComparative, ruleTitle } from "../lib/rules";
import { blockers } from "../lib/status";
import { healthVerdict, noFacts, share as shareOf, type Summary } from "../lib/summary";
import { furthestTrack, trackStats } from "../lib/tracks";
import { plural } from "../lib/words";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; summary: Summary; campaignNames: readonly string[] }>();

type Off = { rank: number; id: string; name: string; rule: string | null; fails: boolean };
// The entity furthest from its own top level, outside the standards that set the repository medal.
// The overview names it, with the rule that holds it, so a reader does not have to search the catalog.
function furthestOff(D: ReportData, S: Summary): Off | null {
  const standards: Record<string, boolean> = {};
  for (const c of (S.repo && S.repo.constituents) || []) standards[c.name] = true;
  let best: Off | null = null;
  for (const name of Object.keys(D.scorecards || {})) {
    if (standards[name] || isComparative(D, name)) continue;
    const sc = D.scorecards[name];
    const levels = sc.levels || [];
    const top = levels[levels.length - 1];
    for (const id of Object.keys((D.scores || {})[name] || {})) {
      const score = D.scores[name][id];
      if (!score || score.level === "skipped" || score.level === top) continue;
      const unrun = unrunIn(sc, score);
      const idx = levels.indexOf(score.level);
      let gap = idx < 0 ? levels.length : levels.length - 1 - idx;
      if (unrun.length) gap += 1;
      const fails = Object.keys(score.rules || {}).filter(k => score.rules[k] === "fail");
      const next = idx >= 0 ? levels[idx + 1] : top;
      const held = next ? blockers(sc, score, next) : [];
      const rule = (fails.length ? held[0] || fails[0] : unrun[0]) || null;
      const rank = gap * 1000 + fails.length * 10 + unrun.length;
      const b = best as Off | null;
      if (!b || rank > b.rank || (rank === b.rank && (id < b.id || (id === b.id && name < b.name))))
        best = { rank, id, name, rule, fails: !!(rule && fails.indexOf(rule) >= 0) };
    }
  }
  return best;
}

const reading = useReading();
// Sections the navigation omits. The status card says so, the way a first run says nothing is scored.
const absent = computed(() => {
  const missing: string[] = [];
  if (!Object.keys(props.data.tracks || {}).length) missing.push("tracks");
  if (!props.campaignNames.length) missing.push("campaigns");
  if (!Object.keys(props.data.comparisons || {}).length) missing.push("comparison");
  if (!missing.length) return "";
  const list = missing.length === 1 ? missing[0] : missing.slice(0, -1).join(", ") + " or " + missing[missing.length - 1];
  return "This portal has no " + list + ", so " + (missing.length === 1 ? "that section is" : "those sections are") + " not in the navigation.";
});

const verdict = computed(() => {
  const v = healthVerdict(props.data, props.summary, props.campaignNames);
  const at = v.indexOf(": ");
  const needs = at > 0 && v.indexOf("Needs") === 0;
  const almost = at > 0 && v.indexOf("Almost") === 0;
  return {
    needs, almost,
    head: at > 0 ? v.slice(0, at) : v,
    rest: at > 0 ? v.slice(at + 2).replace(/^./, ch => ch.toUpperCase()) : null,
    tone: needs ? "none" : almost ? "bronze" : "gold",
  };
});

// With no repository level: the furthest track's lowest scorecard, as its track card names it; with no tracks, every scorecard's.
const plain = computed(() => {
  if (!verdict.value.needs && !verdict.value.almost) return null;
  const D = props.data;
  const target = furthestTrack(D, props.summary);
  const cards = trackStats(D, props.summary, target || undefined).cards;
  // The weakest scorecard on these cards, when lifting it does not move the track.
  const lead = verifiedMover(D, cards);
  const wk = cards[0] && cards[0].floor && !isTop(D, cards[0].row.name, cards[0].floor) ? cards[0] : null;
  const track = wk && ((D.scorecards || {})[wk.row.name] || {}).track;
  const why = !lead || !wk || !track || lead.r.name === wk.row.name ? "" : " " + title(D, wk.row.name) + " is the lowest level on this track and does not move it until those entities reach its top level.";
  return { cards, why, label: target ? "Track progress · " : "Next step · " };
});

const repo = computed(() => {
  const D = props.data;
  const R = props.summary.repo;
  if (!R) return null;
  const level = R.floor;
  const rated = " The repository is rated by the weakest of its " + plural(R.constituents.length, "standard") + ".";
  let sentence = R.next ? "Held at " + level + " by " + plural(R.holding.length, "standard") + ", listed below." + rated : "Every one of its " + plural(R.constituents.length, "standard") + " is at the top level.";
  const wins = R.ladder.slice().reverse()
    .filter(l => l !== "none" && l !== level)
    .map(l => {
      const n = R.constituents.filter(c => c.level === l).length;
      return n ? plural(n, "standard") + " at " + l : null;
    })
    .filter(Boolean);
  const capped = R.holding.filter(c => c.level === c.top);
  const liftNames = R.holding.filter(c => c.level !== c.top).map(c => title(D, c.name));
  if (R.next && capped.length)
    // Lead with the cause: the capping standard is fully met, it just has no higher level to reach.
    sentence = "Capped at " + level + ": " + capped.map(c => title(D, c.name)).join(", ") +
      (capped.length === 1 ? " is fully met, but its top level is " : " are fully met, but their top level is ") + level +
      ", so the repository cannot rise until " + (capped.length === 1 ? "its owner adds" : "their owners add") + " a " + R.next + " level." +
      (liftNames.length ? " After that, " + plural(liftNames.length, "more standard needs", "more standards need") + " " + R.next + "." : "") + rated;
  let climb: { there: number; share: number; blockedBy: string; label: string } | null = null;
  if (R.next) {
    const next = R.next;
    const rank = (l: string) => R.ladder.indexOf(l);
    const there = R.constituents.filter(c => rank(c.level) >= rank(next)).length;
    const blockedBy = capped.length ? capped.map(c => title(D, c.name)).join(", ") : "";
    climb = {
      there, blockedBy,
      share: shareOf(there, R.constituents.length),
      label: there + " of " + R.constituents.length + " repository standards at " + next + " or above" + (blockedBy ? "; blocked until " + blockedBy + " gains a " + next + " level" : ""),
    };
  }
  const rungs = R.ladder.map(l => ({
    level: l,
    here: R.constituents.filter(c => c.level === l).map(c => {
      const done = c.level === c.top;
      const caps = done && R.next && c.level === level;
      return {
        name: c.name,
        cls: caps ? "capped" : done ? "done" : undefined,
        caps, done,
        title: caps ? c.name + ": at its only top level, " + c.level + ", which holds the repository there" : done ? c.name + ": already at its top level, " + c.level : c.name,
      };
    }),
  }));
  const ceiling = R.ceiling !== R.ladder[R.ladder.length - 1] && R.ceiling !== level
    ? " " + plural(R.constituents.filter(c => c.top === R.ceiling).length, "standard tops", "standards top") + " out at " + R.ceiling + ", so " + R.ceiling + " is the highest level the repository can reach."
    : "";
  return { R, level, sentence, wins, capped, holdingCount: R.holding.length, climb, rungs, ceiling, off: furthestOff(D, props.summary) };
});

function seeThem(event: MouseEvent) {
  const h = (event.currentTarget as HTMLElement).closest(".seikika-report")?.querySelector("#need-att");
  if (h) h.scrollIntoView({ behavior: "smooth", block: "start" });
}
</script>

<template>
  <section v-if="noFacts(summary)" class="hero first-run" aria-label="Status">
    <div>
      <div class="kicker">{{ reading() ? "Still reading" : "First run" }}</div>
      <h2 class="levelword">Not scored yet</h2>
      <p v-if="reading()" class="verdict">Levels appear here once the sources have been read.</p>
      <p v-else class="verdict">No connector has delivered facts, so no entity has a level.</p>
      <div v-if="!reading()" class="next"><b>{{ "Next: " }}</b>{{ "run " }}<code>seikika doctor</code>{{ " in the repository to see which connector or tool is missing, then " }}<code>seikika report</code>{{ " again. Connectors are listed under " }}<code>connectors:</code>{{ " in the portal's " }}<code>seikika.yaml</code>{{ ". The " + plural(summary.rows.length, "scorecard") + " below will fill in." }}</div>
      <p v-if="absent" class="sub" style="margin:8px 0 0">{{ absent }}</p>
    </div>
  </section>
  <section v-else-if="!repo" class="hero plain" :style="{ '--lvl': fill(verdict.tone), '--lvl-ink': ink(verdict.tone) }" aria-label="Status">
    <div>
      <div class="kicker">Status</div>
      <h2 class="levelword">{{ verdict.head }}</h2>
      <p v-if="verdict.rest != null" class="verdict">{{ verdict.rest }}</p>
      <NextMedal v-if="plain" :data="data" :cards="plain.cards" :label="plain.label" :why="plain.why" />
      <p v-if="summary.rows.length" class="sub" style="margin:8px 0 0">No overall level: this portal does not combine its scorecards into one level for the repository, so each scorecard stands on its own.</p>
      <p v-if="absent" class="sub" style="margin:8px 0 0">{{ absent }}</p>
    </div>
  </section>
  <section v-else class="hero" :style="{ '--lvl': fill(repo.level), '--lvl-ink': ink(repo.level) }" aria-label="Status">
    <div class="status-lead">
      <div class="kicker">Status</div>
      <h2 class="levelword" :style="{ color: ink(verdict.tone) }">{{ verdict.head }}</h2>
      <p v-if="verdict.rest != null" class="verdict">{{ verdict.rest + " " }}<button class="link" @click="seeThem">See them ↓</button></p>
      <p v-if="absent" class="sub" style="margin:8px 0 0">{{ absent }}</p>
    </div>
    <div>
      <div class="badge-big"><MedalIcon :level="repo.level" :size="72" /><div><div class="kicker">Repository level</div><h2 class="levelword">{{ repo.level }}</h2></div></div>
      <p class="verdict">{{ repo.sentence }}</p>
      <p v-if="repo.wins.length" class="wins"><b>{{ "✓ Already: " }}</b>{{ repo.wins.join(" · ") }}</p>
      <p v-if="repo.off" class="attn"><b>{{ "One entity, apart from the repository level: " }}</b><a :href="hrefTo('entity/' + enc(repo.off.id))">{{ shortId(repo.off.id) }}</a>{{ " on " }}<a :href="hrefTo('scorecard/' + enc(repo.off.name))">{{ title(data, repo.off.name) }}</a><span
        v-if="repo.off.rule">{{ repo.off.fails ? ", held by " : ", waiting on " }}<a :href="hrefTo('rule/' + enc(repo.off.name) + '/' + enc(repo.off.rule))">{{ ruleTitle(repo.off.name, repo.off.rule) }}</a>{{ repo.off.fails ? ", which fails." : ", which was not run in this build." }}</span><template v-else>.</template></p>
      <div v-if="!repo.R.next" class="next"><b>{{ "Top of the ladder. " }}</b>Every repository standard is at its highest level.</div>
      <div v-else-if="!repo.capped.length" class="next"><b>{{ "Next: " }}</b>{{ "reach " }}<LevelBadge :level="repo.R.next" />{{ " by lifting " + plural(repo.holdingCount, "standard") + " to " + repo.R.next + ", listed below." }}</div>
      <div v-if="repo.climb && repo.R.next" :class="'climb' + (repo.climb.blockedBy ? ' blocked' : '')">
        <div class="climb-head"><span>{{ "Toward " }}<LevelBadge :level="repo.R.next" /></span><span class="sub">{{ repo.climb.there + " of " + repo.R.constituents.length + " standards there (" + repo.climb.share + "%)" }}</span></div>
        <div v-if="repo.climb.blockedBy" class="climb-track">
          <div class="climb-bar" role="img" :aria-label="repo.climb.label"><span :style="{ width: repo.climb.share + '%', background: ink(repo.R.next) }"></span></div>
          <span class="climb-lock" :title="'No ' + repo.R.next + ' level exists yet on ' + repo.climb.blockedBy"><LockIcon />{{ " blocked by a missing level" }}</span>
        </div>
        <div v-else class="climb-bar" role="img" :aria-label="repo.climb.label"><span :style="{ width: repo.climb.share + '%', background: ink(repo.R.next) }"></span></div>
        <ul>
          <li v-for="c in repo.R.holding" :key="c.name" :class="c.level === c.top ? 'stuck' : undefined"><span class="mark" aria-hidden="true">{{ c.level === c.top ? "⊘" : "↑" }}</span><span><a
            :href="hrefTo('scorecard/' + enc(c.name))">{{ title(data, c.name) }}</a><StuckNote v-if="c.level === c.top" :data="data" :name="c.name" :next="repo.R.next" /><span v-else class="sub">{{ " lift from " + c.level + " to " + repo.R.next }}</span></span></li>
        </ul>
      </div>
    </div>
    <div>
      <h3 style="margin-top:0">Where each repository standard stands</h3>
      <div class="ladder" :style="{ '--steps': repo.R.ladder.length }" aria-label="Repository standards by lowest level">
        <div v-for="rung in repo.rungs" :key="rung.level" :class="'rung' + (rung.level === repo.level ? ' here' : '') + (rung.here.length ? '' : ' vacant')" :style="{ '--lvl': fill(rung.level) }">
          <div class="rh"><MedalIcon :level="rung.level" :size="22" />{{ rung.level }}<span class="n">{{ rung.here.length }}</span></div>
          <template v-if="!rung.here.length">
            <div v-if="rung.level === 'none'" class="empty good">✓ No repository standard at none</div>
            <div v-else class="empty">—</div>
          </template>
          <a v-for="c in rung.here" :key="c.name" :href="hrefTo('scorecard/' + enc(c.name))" :class="c.cls" :title="c.title">{{ title(data, c.name) }}<span v-if="c.caps" class="capmark"><LockIcon />{{ " at its top level, so it caps the repository" }}</span><span
            v-else-if="c.done" class="topmark">✓ top level</span></a>
        </div>
      </div>
      <p class="sub" style="margin:10px 0 0">{{ "Only these standards set the repository level. The other scorecards rate single entities, such as one rule or one skill, and are listed below." + repo.ceiling }}</p>
    </div>
  </section>
</template>
