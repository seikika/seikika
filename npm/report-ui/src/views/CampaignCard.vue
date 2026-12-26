<script setup lang="ts">
/** One campaign as a card: its progress to target, its title, how many entities to go and the days left (`campaignCard`). */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import GoalBar from "../components/GoalBar.vue";
import { campaignStanding, campaignState, includeProgress } from "../lib/campaigns";
import { enc } from "../lib/href";
import { daysLeft } from "../lib/status";
import { plural } from "../lib/words";
import type { ReportData } from "../types";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import { finish } from "../lib/portfolio";
import { campaignRole } from "../lib/roles";
import { trackTitle } from "../lib/tracks";
import { firstSentence } from "../lib/words";

const props = defineProps<{ data: ReportData; name: string; current?: boolean; detailed?: boolean }>();
const role = computed(() => campaignRole(props.data, props.name));
const view = computed(() => {
  const c = (props.data.campaigns || {})[props.name];
  const state = campaignState(c);
  const pct = c.percent == null ? 0 : c.percent;
  const target = c.targetPercent == null ? 100 : c.targetPercent;
  const days = daysLeft(c.end);
  const each = includeProgress(props.data, c);
  const toGo = each.reduce((n, p) => n + (p.met ? 0 : p.below), 0);
  // A campaign with no shared scope still has a share. Draw that share like every other card,
  // and keep "on target" for a card that has met the target.
  const rated = each.reduce((n, p) => n + (p.known ? p.rated : 0), 0);
  const meeting = each.reduce((n, p) => n + (p.known ? p.rated - p.below : 0), 0);
  let drawn = state;
  let drawnPct = pct;
  let drawnEach = each;
  const standing = campaignStanding(props.data, c);
  if (state === "empty" && rated && standing !== "empty") {
    drawnPct = Math.floor((100 * meeting) / rated);
    drawn = standing;
    drawnEach = [];
  }
  let status =
    drawn === "empty"
      ? toGo
        ? { cls: "pill bad", text: plural(toGo, "entity", "entities") + " to go" }
        : { cls: "pill", text: rated ? "waiting for scorecards" : "not scored yet" }
      : drawn === "on"
        ? { cls: "pill good", text: "on target" }
        : { cls: "pill bad", text: plural(state === "empty" ? toGo : (c.inScope || 0) - (c.meeting || 0), "entity", "entities") + " to go" };
  // Nothing in scope has a result yet, so there is no share to state and nothing to count down.
  if (drawn !== "on" && drawn !== "empty" && !c.inScope && !rated) {
    drawn = "empty";
    status = { cls: "pill", text: "waiting for scorecards" };
  }
  return {
    drawn, drawnPct, drawnEach, target, status,
    plan: finish(c),
    title: c.title || props.name,
    blurb: c.description ? firstSentence(c.description).replace(/`/g, "") : "",
    track: c.track ? trackTitle(props.data, c.track) : "",
    tail: days != null && days >= 0 && c.status !== "ended" ? " · " + plural(days, "day") + " left" : c.status === "ended" ? " · ended" : "",
  };
});
</script>

<template>
  <a :href="hrefTo('campaign/' + enc(name))" :class="['card', { 'sk-meta-surface': role === 'meta' }]" :data-role="role === 'meta' ? 'meta' : undefined" :aria-current="current ? 'true' : undefined">
    <GoalBar :state="view.drawn" :pct="view.drawnPct" :target="view.target" :each="view.drawnEach" />
    <div><div class="t">{{ view.title }}</div><div class="s"><span :class="view.status.cls">{{ view.status.text }}</span>{{ view.tail }}</div>
      <div v-if="view.plan?.needed" class="s"><b>{{ view.plan.needed }} more needed</b> at current scope</div>
      <template v-if="detailed"><p v-if="view.blurb" class="s card-blurb">{{ view.blurb }}</p><div v-if="view.track || role === 'meta'" class="s"><RoleMark v-if="role === 'meta'" role="meta" />{{ view.track ? "Track: " + view.track : "" }}</div></template></div>
  </a>
</template>
