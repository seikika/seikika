<script setup lang="ts">
/**
 * The other members of an entity's kind beside its page, weakest first, so a reader can step from
 * one to the next without going back to the kind. Open by default; folded, it is a column of level
 * dots. The choice is remembered. A long kind gets a filter, and the list stops at `LIMIT` with a
 * link to the kind. A public catalog shows no levels.
 */
import { computed, ref } from "vue";
import { hrefTo } from "../lib/nav";
import { kindListPath, catalogEntityPath } from "../lib/routes";
import { kindNoun } from "../lib/kinds";
import { fill } from "../lib/levels";
import { rankLevel } from "../lib/rules";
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
  return typeof named === "string" ? named : shortId(id);
}
const levels = computed(() => !props.data.publicCatalog);
const members = computed(() => (props.data.catalog?.[props.kind] ?? []).map(id => {
  const level = levels.value ? props.summary.worst[id] : undefined;
  const state = props.summary.worstState.get(id);
  return { id, label: nameOf(id), level, state, href: hrefTo(catalogEntityPath(props.data, id)) };
}).sort((a, b) => rankLevel(a.level) - rankLevel(b.level) || a.label.localeCompare(b.label)));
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
      <a v-if="!folded" class="kr-title" :href="hrefTo(kindListPath(kind, role, data.kinds))">{{ plural.charAt(0).toUpperCase() + plural.slice(1) }} <small>{{ fmt(members.length) }}</small></a>
      <button type="button" class="kr-toggle" :aria-expanded="!folded" :title="folded ? 'Show the list of ' + plural : 'Fold the list to level dots'" @click="toggle">
        <span aria-hidden="true">{{ folded ? "»" : "«" }}</span><span class="sr">{{ folded ? "Show " + plural : "Fold " + plural }}</span>
      </button>
    </div>
    <label v-if="!folded && members.length > 10" class="kr-filter"><span class="sr">Filter {{ plural }}</span>
      <input v-model="query" type="search" :placeholder="'Filter ' + plural" autocomplete="off" /></label>
    <nav :aria-label="plural">
      <ul>
        <li v-for="m in shown.list" :key="m.id">
          <a :href="m.href" :aria-current="m.id === id ? 'page' : undefined" :title="folded ? m.label + (m.level ? ' · ' + levelWords(m) : '') : undefined">
            <i v-if="levels" class="kr-dot" :class="{ empty: !m.level }" :style="dot(m)" aria-hidden="true"></i><span v-if="!folded" class="kr-name">{{ m.label }}</span><span class="sr">{{ (folded ? m.label : "") + (m.level ? ", " + levelWords(m) : "") }}</span>
          </a>
        </li>
      </ul>
      <a v-if="shown.more && !folded" class="kr-more" :href="hrefTo(kindListPath(kind, role, data.kinds))">{{ fmt(shown.more) }} more</a>
    </nav>
    <p v-if="!folded && levels" class="kr-note">Weakest first.</p>
  </aside>
</template>
