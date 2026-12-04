<script setup lang="ts">
/**
 * The level an entity holds: its medal, the lowest established level, one line per scorecard so a level
 * is never blended with a scorecard that has none, and its checks by outcome. `compact` leaves the
 * reasons to the report card below it: a level per scorecard, and the totals.
 */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import MedalIcon from "../components/MedalIcon.vue";
import { entityScores } from "../lib/entity-scores";
import { enc } from "../lib/href";
import { KNOWN, ink, ownLevel } from "../lib/levels";
import { title } from "../lib/rings";
import type { Summary } from "../lib/summary";
import { plural } from "../lib/words";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; summary: Summary; id: string; compact?: boolean }>();
const m = computed(() => entityScores(props.data, props.summary, props.id));
const strongStyle = computed(() => {
  const { whollyUnset, shown, kind } = m.value;
  return "color:" + (whollyUnset ? "var(--muted)" : ink(shown)) + (whollyUnset || KNOWN.indexOf(ownLevel(props.data, kind, shown)) < 0 ? ";text-transform:none" : "");
});
const totals = computed(() => {
  const t = m.value.total;
  return [
    t.pass + " of " + plural(t.all, "check passes", "checks pass") + " on evidence",
    t.fail ? plural(t.fail, "failure") : "",
    t.unrun ? plural(t.unrun, "check was not run", "checks were not run") : "",
    t.unassessed ? plural(t.unassessed, "check is not assessed yet", "checks are not assessed yet") + ", not counted as " + (t.unassessed === 1 ? "a pass" : "passes") : "",
  ].filter(Boolean).join(" · ");
});
// The scorecard's block sits elsewhere on the page (in the scores beside this header), so it is found by its link.
function jump(event: MouseEvent, name: string) {
  const scope = (event.currentTarget as HTMLElement).closest(".report-entity-details, .view") ?? document;
  const row = [...scope.querySelectorAll<HTMLDetailsElement>("details.rc-row")].find(r => r.dataset.scorecard === name);
  if (row) {
    row.open = true;
    row.scrollIntoView({ behavior: "smooth", block: "start" });
    row.querySelector<HTMLElement>("summary")?.focus({ preventScroll: true });
    return;
  }
  const href = hrefTo("scorecard/" + enc(name));
  const block = [...scope.querySelectorAll<HTMLElement>(".sc-block")].find(b => b.querySelector("h3 a")?.getAttribute("href") === href);
  if (!block) return;
  block.scrollIntoView({ behavior: "smooth", block: "start" });
  const h = block.querySelector<HTMLElement>("h3 a");
  if (h) h.focus({ preventScroll: true });
}
</script>

<template>
  <div v-if="m.shown || m.whollyUnset" :class="'elevel' + (m.mixed ? ' split' : '')">
    <template v-if="!m.mixed">
      <span v-if="m.whollyUnset" title="Checks this level needs were not run, so it is not established."><MedalIcon level="not scored" :size="52" /></span>
      <span v-else-if="m.shownHollow" class="medal-hollow" title="No agent has assessed the scorecard that sets this level, so it may not hold."><MedalIcon :level="m.shown!" :size="52" /></span>
      <MedalIcon v-else :level="m.shown!" :size="52" />
    </template>
    <div>
      <strong v-if="!m.mixed" :style="strongStyle">{{ m.whollyUnset ? "Not run in this build" : ownLevel(data, m.kind, m.shown) }}<span v-if="!m.whollyUnset && m.atTop" class="topmark">{{ " ✓ top" + (KNOWN.indexOf(m.shown!) < 0 ? " level" : "") }}</span></strong>
      <span v-if="data.entityObservations?.[id]?.length && m.shown && !m.mixed" class="sub">Lowest published level</span>
      <span v-if="compact && !m.mixed" class="held"><template v-for="(line, i) in m.lines" :key="line.name">{{ i ? " · " : "" }}<button class="link" @click="jump($event, line.name)">{{ title(data, line.name) }}</button>{{ ": " + (line.unrun ? "not established" : line.hollow ? "provisional " + line.rung : line.rung) }}</template></span>
      <template v-for="line in compact && !m.mixed ? [] : m.lines" :key="line.name">
        <template v-if="line.unrun">
          <span class="held"><strong v-if="m.mixed" style="color:var(--muted);text-transform:none"><button class="link" @click="jump($event, line.name)">{{ title(data, line.name) }}</button>: no medal</strong><button v-else class="link" @click="jump($event, line.name)">{{ title(data, line.name) }}</button>{{ compact ? "" : (m.mixed ? ". " : " is not established. ") + line.words + " This scorecard shows no medal until they run." }}</span>
          <span v-if="line.failSentence && !compact" class="held">{{ line.failSentence }}</span>
        </template>
        <span v-else class="held"><span v-if="m.mixed && !line.hollow" class="mini"><MedalIcon :level="line.level" :size="22" /></span><strong v-if="m.mixed"
          :style="(line.hollow ? 'color:var(--muted)' : 'color:' + ink(line.level)) + ';text-transform:none'"><button class="link" @click="jump($event, line.name)">{{ title(data, line.name) }}</button>{{ line.hollow ? ": provisional " + line.rung + ", not held" : ": " + line.rung }}</strong><button v-else class="link" @click="jump($event, line.name)">{{ title(data, line.name) }}</button>{{ (m.mixed ? "" : " is " + line.rung) + (line.hollow && !m.mixed ? ", provisional, not held until an agent assesses it" : "") + (compact ? "" : line.hold) + "." }}</span>
      </template>
      <span v-if="m.total.all" class="sub">{{ totals }}</span>
    </div>
  </div>
</template>
