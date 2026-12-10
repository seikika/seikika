<script setup lang="ts">
/**
 * Every scorecard's level for one entity, as a row of small chips under its name: a medal, the level
 * word and the scorecard, each linking to that scorecard. No level is blended or singled out, so the
 * entity stays the heading; a chip at its scorecard's top level carries a check, and the rule that
 * holds the next level is in its title and its screen-reader text. The checks' totals follow, quietly,
 * unless `noTotals`: on a block-based page each standings row counts its own checks.
 */
import { computed } from "vue";
import MedalIcon from "../components/MedalIcon.vue";
import { entityScores } from "../lib/entity-scores";
import { enc } from "../lib/href";
import { fill, ink, ownLevel } from "../lib/levels";
import { hrefTo } from "../lib/nav";
import { hasBothRoles, sideOf } from "../lib/roles";
import { kindRole, scorecardRole } from "@seikika/ui/standard-role";
import { title } from "../lib/rings";
import type { Summary } from "../lib/summary";
import { plural } from "../lib/words";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; summary: Summary; id: string; noTotals?: boolean }>();
const m = computed(() => entityScores(props.data, props.summary, props.id));

interface Chip { name: string; title: string; href: string; level: string; word: string; state: "held" | "provisional" | "unrun"; top: boolean; note: string; other: boolean }
// A scorecard from the other side, such as a meta-standard on a language, says so and comes last:
// it sets none of the entity's levels elsewhere in the report.
const side = computed(() => hasBothRoles(props.data) ? sideOf(kindRole(m.value.kind, props.data.kinds)) : null);
const chips = computed<Chip[]>(() => m.value.lines.map((line): Chip => {
  const card = props.data.scorecards[line.name];
  const levels = card?.levels || [];
  const other = Boolean(side.value && sideOf(scorecardRole(card)) !== side.value);
  const base = { name: line.name, title: title(props.data, line.name), href: hrefTo("scorecard/" + enc(line.name)), other };
  if (line.unrun) return { ...base, level: "not scored", word: "unconfirmed", state: "unrun", top: false, note: line.words + (line.failSentence ? " " + line.failSentence : "") };
  const top = line.level === levels[levels.length - 1];
  const hold = line.hold.replace(/^\.\s*/, "");
  return {
    ...base, level: line.level, word: line.rung, state: line.hollow ? "provisional" : "held", top,
    note: [top ? "Top level of this scorecard." : hold ? hold + "." : "", line.hollow ? "Unconfirmed: no agent has reviewed it yet." : "",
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
const kind = computed(() => m.value.kind);
</script>

<template>
  <div v-if="chips.length" class="lvchips">
    <ul :aria-label="'Levels by scorecard'">
      <li v-for="chip in chips" :key="chip.name">
        <a class="lvchip" :href="chip.href" :data-state="chip.state" :data-level="chip.level" :title="chip.note || undefined"
          :style="chip.state === 'unrun' ? undefined : { '--lv-ink': ink(chip.level), '--lv-fill': fill(chip.level) }">
          <MedalIcon :level="chip.level" :size="18" />
          <span class="lvchip-level">{{ chip.state === "unrun" ? chip.word : ownLevel(data, kind, chip.level, chip.name) }}<span v-if="chip.top" class="lvchip-top" aria-hidden="true"> ✓</span></span>
          <span class="lvchip-card"><template v-if="chip.other">{{ side === "standard" ? "Meta-standard" : "Standard" }} · </template>{{ chip.title }}</span>
          <span v-if="chip.note" class="sr">. {{ chip.note }}</span>
        </a>
      </li>
    </ul>
    <p v-if="m.total.all && !noTotals" class="lvchips-total sub">{{ totals }}</p>
  </div>
</template>
