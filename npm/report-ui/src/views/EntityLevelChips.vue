<script setup lang="ts">
/** Keep scorecard titles linked to the standard. Counts lead to this entity's supporting checks. */
import { jumpToChecks } from "../lib/jump-to-checks";
import { cardStanding } from "../lib/standing";
import { computed } from "vue";
import MedalIcon from "../components/MedalIcon.vue";
import { entityScores } from "../lib/entity-scores";
import { enc } from "../lib/href";
import { fill, ink, scoredNothing } from "../lib/levels";
import { hrefTo } from "../lib/nav";
import { hasBothRoles, sideOf } from "../lib/roles";
import { kindRole, scorecardRole } from "@seikika/ui/standard-role";
import { title } from "../lib/rings";
import type { Summary } from "../lib/summary";
import { plural } from "../lib/words";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; summary: Summary; id: string; noTotals?: boolean }>();
const m = computed(() => entityScores(props.data, props.summary, props.id));

interface Chip { name: string; title: string; href: string; level: string; word: string; state: "held" | "provisional" | "unrun"; top: boolean; count: string; note: string; other: boolean }
// A scorecard from the other side, such as a meta-standard on a language, says so and comes last:
// it sets none of the entity's levels elsewhere in the report.
const side = computed(() => hasBothRoles(props.data) ? sideOf(kindRole(m.value.kind, props.data.kinds)) : null);
const chips = computed<Chip[]>(() => m.value.lines.map((line): Chip => {
  const card = props.data.scorecards[line.name];
  const score = props.data.scores[line.name][props.id];
  const standing = cardStanding(props.data, props.summary, props.id, line.name);
  const waived = Object.values(score.rules || {}).filter(status => status === "waived").length;
  const count = standing.checks
    ? standing.pass + " of " + standing.checks + " passed" + (waived ? " (" + waived + " waived)" : "")
    : "";
  const other = Boolean(side.value && sideOf(scorecardRole(card)) !== side.value);
  const base = { count, name: line.name, title: title(props.data, line.name), href: hrefTo("scorecard/" + enc(line.name)), other };
  if (line.unrun) return { ...base, level: "not scored", word: "unconfirmed", state: "unrun", top: false, note: line.words + (line.failSentence ? " " + line.failSentence : "") };
  const top = standing.state === "top" && !line.hollow;
  const hold = line.hold.replace(/^\.\s*/, "");
  return {
    ...base, level: line.level, word: line.rung, state: line.hollow ? "provisional" : "held", top,
    note: [hold ? hold + "." : "", line.hollow ? "No agent has reviewed it yet." : "",
      other ? (side.value === "standard" ? "A meta-standard: it does not count toward this entity's level." : "A standard: it does not count toward this entity's level.") : ""].filter(Boolean).join(" "),
  };
}).sort((a, b) => Number(a.other) - Number(b.other)));
const totals = computed(() => {
  const t = m.value.total;
  return [
    t.pass + " of " + plural(t.all, "check passes", "checks pass"),
    t.fail ? plural(t.fail, "failure") : "",
    t.unrun ? plural(t.unrun, "not run", "not run") : "",
    t.unassessed ? plural(t.unassessed, "awaiting assessment", "awaiting assessment") : "",
  ].filter(Boolean).join(" · ");
});
const skipped = computed(() => m.value.cards.filter(name => props.data.scores[name][props.id].level === "skipped"));
const outside = computed(() => skipped.value.filter(name => !scoredNothing(props.data, name)));
const silent = computed(() => skipped.value.filter(name => scoredNothing(props.data, name)));
</script>

<template>
  <div v-if="chips.length" class="lvchips">
    <ul :aria-label="'Levels by scorecard'">
      <li v-for="chip in chips" :key="chip.name" class="lvchip" :data-state="chip.state" :data-level="chip.level"
          :style="chip.state === 'unrun' ? undefined : { '--lv-ink': ink(chip.level), '--lv-fill': fill(chip.level) }">
        <a class="lvchip-card" :href="chip.href" :title="chip.note || undefined"><template v-if="chip.other">{{ side === "standard" ? "Meta-standard" : "Standard" }} · </template>{{ chip.title }}</a>
        <span v-if="chip.note" class="sr">{{ chip.note }}</span>
        <div class="lvchip-evidence">
          <span class="lvchip-level"><MedalIcon :level="chip.level" :size="18" />{{ chip.word }}</span>
          <span v-if="chip.top" class="lvchip-top">Top level</span>
          <span v-else-if="chip.state === 'provisional'" class="provisional">Unconfirmed</span>
          <a v-if="chip.count" class="lvchip-count" :href="chip.href" @click="jumpToChecks($event, chip.name)">{{ chip.count }}<span class="sr"> · {{ chip.title }} checks</span><span aria-hidden="true"> ↓</span></a>
        </div>
      </li>
    </ul>
    <p v-if="outside.length" class="lvchips-total sub">Outside scope · <template v-for="(name, i) in outside" :key="name">{{ i ? ", " : "" }}<a :href="hrefTo('scorecard/' + enc(name))">{{ title(data, name) }}</a></template></p>
    <p v-if="silent.length" class="lvchips-total sub">No results yet, for this entity or any other · <template v-for="(name, i) in silent" :key="name">{{ i ? ", " : "" }}<a :href="hrefTo('scorecard/' + enc(name))">{{ title(data, name) }}</a></template></p>
    <p v-if="m.total.all && !noTotals" class="lvchips-total sub">{{ totals }}</p>
  </div>
</template>
