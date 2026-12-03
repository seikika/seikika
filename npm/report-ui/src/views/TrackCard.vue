<script setup lang="ts">
/** One track as a card: its ring, its scorecards' bars and medals, the next step and its weakest scorecard (`trackCard`). */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import BothCounts from "../components/BothCounts.vue";
import LevelBadge from "../components/LevelBadge.vue";
import LockIcon from "../components/LockIcon.vue";
import MedalIcon from "../components/MedalIcon.vue";
import MoverLine from "../components/MoverLine.vue";
import ProgressRing from "../components/ProgressRing.vue";
import StandingChip from "../components/StandingChip.vue";
import TallyRing from "../components/TallyRing.vue";
import TrackSlots from "../components/TrackSlots.vue";
import { levelName, nextMedal, verifiedMover } from "../lib/campaigns";
import { enc } from "../lib/href";
import { LEVEL_DEF, ONLY_LEVEL } from "../lib/levels";
import { capsRepo, isTop, tallyWords, title } from "../lib/rings";
import { trackPath } from "../lib/routes";
import { LADDER, rankLevel } from "../lib/rules";
import { ringWhy, ringWords, shortWhy } from "../lib/status";
import { prose } from "../lib/text";
import { trackColor, type trackStats } from "../lib/tracks";
import { firstSentence, plural } from "../lib/words";
import type { ReportData } from "../types";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import { trackRole } from "../lib/roles";

type Track = ReturnType<typeof trackStats>;
const props = defineProps<{ data: ReportData; track: Track; flag?: string | null }>();
// TallyRing types its counts as a number record; the track's tally also carries the rule counts and both counting rules, which its words read.
type RingTally = Record<string, number> & { ahead: number; unknown: number };
const tally = computed(() => props.track.verdicts as unknown as RingTally);
const role = computed(() => trackRole(props.data, props.track.name));

// The ring is a share at the top level; entities still at none are the other half of the story.
function atNone(t: Track) {
  // One entity on several scorecards counts once. The row sum stays visible, because the cards below still add to it.
  const n = t.none || 0;
  if (!n) return "";
  const rows = t.noneRows || 0;
  const both = rows > n ? ", on " + plural(rows, "scorecard row", "scorecard rows") : "";
  return "; " + plural(n, "entity", "entities") + " still at none" + both;
}

const view = computed(() => {
  const D = props.data;
  const t = props.track;
  const def = t.def;
  const name = def.title || t.name;
  const slots = !t.compare && t.cards.some(c => !c.row.compare && c.row.scored) && t.pct != null;
  const v = t.verdicts;
  const bothShown = !!(v.both && v.majority != null && !(t.rows.length && v.unknown >= t.rows.length));
  let shelf: { level: string; n: number; own: boolean; gloss: string | null; label: string; suffix: string }[] = [];
  let shelfLabel = "";
  let lead: ReturnType<typeof verifiedMover> = null;
  let wk: Track["cards"][number] | null = null;
  let nm: ReturnType<typeof nextMedal> = null;
  if (!t.compare && t.cards.length) {
    const count: Record<string, number> = {};
    const top: Record<string, number> = {};
    const order: string[] = [];
    for (const c of t.cards) {
      const l = c.floor || "not scored";
      if (!count[l]) {
        count[l] = 0;
        top[l] = 0;
        order.push(l);
      }
      count[l]++;
      if (c.floor && isTop(D, c.row.name, c.floor)) top[l]++;
    }
    order.sort((a, b) => rankLevel(a === "not scored" ? null : a) - rankLevel(b === "not scored" ? null : b));
    shelfLabel = "Scorecards by their weakest entity's level: " + order.map(l => count[l] + " " + l + (top[l] && top[l] < count[l] ? ", " + top[l] + " of them at its top level" : top[l] ? ", at its top level" : "")).join("; ");
    shelf = order.map(l => {
      const own = ONLY_LEVEL.has(l) && LADDER.indexOf(l) < 0;
      const owner = own ? t.cards.find(c => c.floor === l) : null;
      return {
        level: l, own, n: count[l],
        gloss: own ? "The one level " + (owner ? title(D, owner.row.name) : "its scorecard") + " has, so reaching it is the top." + (LEVEL_DEF[l] ? " " + LEVEL_DEF[l] : "") : null,
        label: l === "none" ? "with no medal yet" : levelName(l),
        suffix: own ? " ✓ top" : top[l] === count[l] || ONLY_LEVEL.has(l) ? " ✓ top" : top[l] ? " (" + top[l] + " ✓ top)" : "",
      };
    });
    nm = nextMedal(D, t.cards);
    lead = verifiedMover(D, t.cards);
    wk = t.cards[0] && t.cards[0].floor && !isTop(D, t.cards[0].row.name, t.cards[0].floor) ? t.cards[0] : null;
  }
  const first = t.cards[0];
  const weakest = !t.compare && first && first.floor ? title(D, first.row.name) + " at " + first.floor + (capsRepo(D, first.row.name, first.floor) ? ", its top level, which caps the repository" : isTop(D, first.row.name, first.floor) ? ", its top level" : "") : null;
  const standing = t.compare ? tallyWords(t.verdicts, t.rows.length) : t.pct == null ? "not scored" : (t.averaged > 1 ? t.pct + "% " + ringWords(t) : t.pct + "% of entities at the top level") + (t.capped.length ? ". " + ringWhy(D, t) : "");
  return {
    name, slots, bothShown, shelf, shelfLabel, lead, wk, nm,
    color: trackColor(t),
    href: hrefTo(trackPath(D, t.name)),
    sub: t.compare ? "factors ahead, a segment per factor" : (t.averaged > 1 ? ringWords(t) : "of entities at the top level") + atNone(t),
    blurb: def.description ? prose(firstSentence(def.description)) : null,
    chips: (["ahead", "parity", "behind", "unknown"] as const).filter(k => v[k]),
    aria: name + ": " + standing + (props.flag ? ". " + props.flag : "") + (lead ? ". Next: " + title(D, lead.r.name) : "") + (weakest ? ". Lowest level: " + weakest : ""),
    foot: plural(t.rows.length, t.compare ? "factor" : "scorecard") + (t.campaigns.length ? " · " + plural(t.campaigns.length, "campaign") : ""),
    behind: t.behind.length ? "behind on " + t.behind.join(", ") : v.unknown >= t.rows.length ? "not measured yet" : v.unknown ? "not behind on any measured factor" : "never behind",
  };
});
</script>

<template>
  <div :class="['track', { 'sk-meta-surface': role === 'meta' }]" :data-role="role === 'meta' ? 'meta' : undefined" :style="{ '--tc': view.color }">
    <span v-if="flag" class="flag">{{ flag }}</span>
    <div class="th">
      <TallyRing v-if="track.compare" :v="tally" :n="track.rows.length" :size="60" />
      <ProgressRing v-else :pct="track.pct" :size="60" :color="view.color" :label="track.pct == null ? 'not scored' : track.pct + '% at the top level'" />
      <div><div class="tt"><a :href="view.href" class="tlink" :aria-label="view.aria">{{ view.name }}</a><RoleMark v-if="role === 'meta'" role="meta" /></div><div class="sub">{{ view.sub }}</div></div>
    </div>
    <div v-if="view.blurb" class="td">{{ view.blurb }}</div>
    <template v-if="view.slots">
      <TrackSlots :data="data" :track="track" />
      <div v-if="track.capped.length" class="capnote tcap"><LockIcon />{{ " " + ringWhy(data, track) }}</div>
      <div v-if="track.short.length" class="capnote tcap"><LockIcon />{{ " " + shortWhy(data, track) + "." }}</div>
    </template>
    <template v-if="track.compare">
      <BothCounts v-if="view.bothShown" :v="track.verdicts" :n="track.rows.length" />
      <div v-else class="chips"><StandingChip v-for="k in view.chips" :key="k" :standing="k" :text="track.verdicts[k] + ' ' + k" /></div>
    </template>
    <template v-else-if="track.cards.length">
      <div class="shelf" role="img" :aria-label="view.shelfLabel">
        <span class="sub">Scorecards by medal:</span>
        <span v-for="s in view.shelf" :key="s.level" :class="'sh' + (s.own ? ' own' : '')"><MedalIcon :level="s.level" :size="20" /><b>{{ String(s.n) }}</b>{{ " " }}<abbr
          v-if="s.gloss" class="gloss" tabindex="0" :data-tip="s.gloss">{{ levelName(s.level) }}<span class="sr">{{ " (" + s.gloss + ")" }}</span></abbr><template v-else>{{ s.label }}</template>{{ s.suffix }}</span>
      </div>
      <div v-if="view.lead" class="tnext"><b>{{ "Next: " }}</b><MoverLine :data="data" :mover="view.lead" /></div>
      <div v-if="view.wk && view.wk.floor && (!view.lead || view.lead.r.name !== view.wk.row.name)" class="tnext"><b>{{ "Lowest level: " }}</b><a :href="hrefTo('scorecard/' + enc(view.wk.row.name))">{{ title(data, view.wk.row.name) }}</a>{{ " at " }}<LevelBadge :level="view.wk.floor" />{{ view.lead ? ". Lifting it adds no points until those entities reach its top level." : "" }}</div>
      <template v-if="!view.lead">
        <div v-if="view.nm" class="tnext"><b>{{ "Next medal: " }}</b><a :href="hrefTo('scorecard/' + enc(view.nm.name))">{{ title(data, view.nm.name) }}</a><span
          v-if="view.wk && view.wk.floor && view.nm.name === view.wk.row.name">{{ " at " }}<LevelBadge :level="view.wk.floor" />{{ " → " + view.nm.up }}</span><template v-else>{{ " to " + view.nm.up }}</template>{{ " · " + plural(view.nm.low, "entity", "entities") + " to lift" }}</div>
        <div v-else-if="track.scoredRows < track.cards.length" class="tnext sub">{{ plural(track.cards.length - track.scoredRows, "scorecard is", "scorecards are") + " not scored yet" }}</div>
        <div v-else class="tnext good">✓ Every scorecard is at its top level</div>
      </template>
    </template>
    <div class="foot"><span>{{ view.foot }}</span><span v-if="track.compare">{{ view.behind }}</span></div>
  </div>
</template>
