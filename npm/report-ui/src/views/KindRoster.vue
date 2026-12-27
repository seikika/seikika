<script setup lang="ts">
/**
 * The other members of an entity's kind beside its page, weakest first, so a reader can step from
 * one to the next without going back to the kind. Open by default; folded, it is a column of level
 * dots. The choice is remembered. A long kind gets a filter, and the list stops at `LIMIT` with a
 * link to the kind. A public catalog shows no levels. Scorecards and rules list only the side of the
 * one open, standards or meta-standards, with a link to the other side's index: three standards are
 * not lost among seventeen meta-standards.
 */
import { computed, ref } from "vue";
import { modelPart, roleForEntity } from "@seikika/ui/standard-role";
import { hasBothRoles } from "../lib/roles";
import { hrefTo } from "../lib/nav";
import { kindListPath, catalogEntityPath } from "../lib/routes";
import { fieldValue, kindDisplay } from "../lib/kind-display";
import { kindNoun, kindRated } from "../lib/kinds";
import { decisionFor } from "../lib/verification";
import { fill } from "../lib/levels";
import { rankLevel } from "../lib/rules";
import { reviewTitle, words } from "@seikika/ui/entity";
import { entityNamer } from "../lib/entity-relations";
import { shortId } from "../lib/rings";
import type { Summary } from "../lib/summary";
import { fmt } from "../lib/words";
import type { CatalogReport } from "../types";

const props = defineProps<{ data: CatalogReport; summary: Summary; kind: string; id: string; role?: string }>();
const KEY = "seikika.entity.roster.v1";
const LIMIT = 80;

function saved() {
  try { return localStorage.getItem(KEY) === "folded"; } catch { return false; }
}
const folded = ref(saved());
function toggle() {
  folded.value = !folded.value;
  try { localStorage.setItem(KEY, folded.value ? "folded" : "open"); } catch { /* The choice lasts for this page. */ }
}

// The same name the entity's page heads with: its title, display name or name, else the short id.
function nameOf(id: string) {
  const f = props.data.entities?.[id]?.fields ?? {};
  const named = [f.title, f.displayName, f.name].find(v => typeof v === "string" && v.trim());
  if (typeof named === "string") return named;
  const subjectName = (subject: string) => entityNamer(props.data)(subject) ?? shortId(subject);
  // The column is narrow, so what tells findings apart comes before the rubric that most of them share.
  if (id.startsWith("finding:") && typeof f.subject === "string" && typeof f.criterion === "string") return subjectName(f.subject) + ": " + words(f.criterion);
  return reviewTitle(id, f, subjectName) ?? shortId(id);
}
// A kind no scorecard rates has no levels: its list shows names alone, in name order.
const levels = computed(() => !props.data.publicCatalog && kindRated(props.data, props.kind));
// A scorecard or rule takes its scorecard's side; with both sides in the portal, the list keeps its own.
const definition = computed(() => ["scorecard","rule"].includes(modelPart(props.kind,props.data.kinds) ?? ""));
const side = computed(() => {
  if (!hasBothRoles(props.data) || !definition.value) return null;
  return roleForEntity(props.data, props.id) ?? "standard";
});
const ids = computed(() => {
  const all = props.data.catalog?.[props.kind] ?? [];
  const want = side.value;
  return want ? all.filter(id => (roleForEntity(props.data, id) ?? "standard") === want) : all;
});
const other = computed(() => {
  const want = side.value;
  if (!want) return null;
  const n = (props.data.catalog?.[props.kind] ?? []).length - ids.value.length;
  if (!n) return null;
  const meta = want !== "meta";
  const noun = modelPart(props.kind, props.data.kinds) === "rule" ? (meta ? "meta-standard rules" : "standard rules") : (meta ? "meta-scorecards" : "scorecards");
  return { label: fmt(n) + " " + noun, href: hrefTo(meta ? "scorecards?role=meta" : "scorecards") };
});
const heading = computed(() => {
  const base = plural.value.charAt(0).toUpperCase() + plural.value.slice(1);
  return side.value === "meta" ? "Meta-" + base.toLowerCase() : base;
});
// Without levels, the kind's own order when its display names one, such as languages by share.
const order = computed(() => levels.value ? undefined : kindDisplay(props.data, props.kind).sortBy);
const sortKey = (id: string) => {
  const by = order.value;
  const v = by ? fieldValue(props.data.entities?.[id]?.fields, by.field) : undefined;
  return typeof v === "number" ? (by!.desc ? -v : v) : Infinity;
};
/** Names that several of these have, such as the build stage of each layer. Their ids tell them apart. */
const repeated = computed(() => {
  const seen = new Set<string>();
  return new Set(ids.value.map(nameOf).filter(name => seen.size === seen.add(name).size));
});
function labelOf(id: string) {
  const name = nameOf(id);
  return repeated.value.has(name) ? name + " · " + id.slice(id.indexOf(":") + 1) : name;
}
const members = computed(() => ids.value.map(id => {
  const decision = decisionFor(props.data, id);
  const level = levels.value && !decision ? props.summary.worst[id] : undefined;
  const state = props.summary.worstState.get(id);
  return { id, decision, label: decision ? decision.subject + " · " + decision.label : labelOf(id), level, state, key: decision ? ["fail", "unknown", "pass", "not_applicable"].indexOf(decision.decision) : sortKey(id), href: hrefTo(catalogEntityPath(props.data, id)) };
}).sort((a, b) => rankLevel(a.level) - rankLevel(b.level) || a.key - b.key || a.label.localeCompare(b.label)));
const query = ref("");
const shown = computed(() => {
  const q = query.value.trim().toLowerCase();
  const all = q ? members.value.filter(m => m.label.toLowerCase().includes(q) || m.id.toLowerCase().includes(q)) : members.value;
  // The current entity stays in a capped list, wherever it sorts.
  const head = all.slice(0, LIMIT);
  const me = all.find(m => m.id === props.id);
  return { list: me && !head.includes(me) ? [...head, me] : head, more: Math.max(0, all.length - LIMIT) };
});
const plural = computed(() => kindNoun(props.data, props.kind));
const dot = (m: { level?: string; state?: string }) => m.level ? { background: m.state ? "transparent" : fill(m.level), borderColor: fill(m.level) } : undefined;
const levelWords = (m: { level?: string; state?: string }) => m.level ? (m.state === "unrun" ? m.level + ", not established" : m.state === "hollow" ? m.level + ", provisional" : m.level) : "";
</script>

<template>
  <aside class="kind-roster" :class="{ folded }" :aria-label="'Other ' + plural">
    <div class="kr-head">
      <a v-if="!folded" class="kr-title" :href="hrefTo(side && modelPart(kind, data.kinds) === 'scorecard' ? (side === 'meta' ? 'scorecards?role=meta' : 'scorecards') : kindListPath(kind, role, data.kinds))">{{ heading }} <small>{{ fmt(members.length) }}</small></a>
      <button type="button" class="kr-toggle" :aria-expanded="!folded" :title="folded ? 'Show the list of ' + plural : 'Fold the list to level dots'" @click="toggle">
        <span aria-hidden="true">{{ folded ? "»" : "«" }}</span><span class="sr">{{ folded ? "Show " + plural : "Fold " + plural }}</span>
      </button>
    </div>
    <label v-if="!folded && members.length > 10" class="kr-filter"><span class="sr">Filter {{ plural }}</span>
      <input v-model="query" type="search" :placeholder="'Filter ' + plural" autocomplete="off" /></label>
    <p v-if="!folded && levels && definition" class="kr-note">Dots show the lowest rating of each definition. Results on the work are separate.</p>
    <nav :aria-label="plural">
      <ul>
        <li v-for="m in shown.list" :key="m.id">
          <a :href="m.href" :aria-current="m.id === id ? 'page' : undefined" :title="folded || definition || m.label.length > 24 ? m.label + (m.level ? ' · ' + levelWords(m) : '') : undefined">
            <i v-if="levels && !m.decision" class="kr-dot" :class="{ empty: !m.level }" :style="dot(m)" aria-hidden="true"></i><span v-if="m.decision && folded" aria-hidden="true">{{ m.decision.label[0] }}</span><span v-if="!folded" class="kr-name">{{ m.label }}</span><span class="sr">{{ (folded ? m.label : "") + (m.level ? ", " + levelWords(m) : "") }}</span>
          </a>
        </li>
      </ul>
      <a v-if="shown.more && !folded" class="kr-more" :href="hrefTo(kindListPath(kind, role, data.kinds))">{{ fmt(shown.more) }} more</a>
    </nav>
    <p v-if="!folded && levels" class="kr-note">{{ decisionFor(data, id) ? "Failures and unknowns first." : "Weakest first." }}</p>
    <p v-if="!folded && other" class="kr-note kr-other"><a :href="other.href">{{ other.label }} →</a></p>
  </aside>
</template>
