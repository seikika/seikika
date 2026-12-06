<script setup lang="ts">
/**
 * One side of the catalog's kinds, under its Catalog item in the rail: a disclosure that opens a list
 * of kinds by group, each with its entity count. A long list gets a filter. It opens by itself while
 * the reader is in that side's catalog, and otherwise remembers whether the reader left it open.
 */
import { computed, ref, watch } from "vue";
import { fmt } from "../lib/words";

/** One kind in the list. */
export interface RailKind { kind: string; label: string; count: number; href: string }
const props = defineProps<{
  /** Kind groups in rail order; a group with one title shows no heading when it is the only one. */
  groups: { title: string; kinds: RailKind[] }[];
  /** The kind the reader is looking at, if any. */
  current?: string;
  /** Whether the reader is in this side's catalog, which opens the list. */
  inside: boolean;
  /** Remembers the open state, per side. */
  storageKey: string;
  /** Accessible name of the list. */
  label: string;
}>();

const total = computed(() => props.groups.reduce((n, g) => n + g.kinds.length, 0));
function saved() {
  try { return localStorage.getItem(props.storageKey) === "open"; } catch { return false; }
}
// Inside the catalog the list is open unless the reader closed it there; elsewhere it keeps their choice.
const chosen = ref(saved());
const closedInside = ref(false);
watch(() => props.inside, inside => { if (!inside) closedInside.value = false; });
const open = computed(() => props.inside ? !closedInside.value : chosen.value);
function toggle() {
  if (props.inside) {
    closedInside.value = !closedInside.value;
    return;
  }
  chosen.value = !chosen.value;
  try { localStorage.setItem(props.storageKey, chosen.value ? "open" : "closed"); } catch { /* The choice lasts for this page. */ }
}
const query = ref("");
const shown = computed(() => {
  const q = query.value.trim().toLowerCase();
  return props.groups
    .map(g => ({ ...g, kinds: q ? g.kinds.filter(k => k.label.toLowerCase().includes(q) || k.kind.toLowerCase().includes(q)) : g.kinds }))
    .filter(g => g.kinds.length);
});
const id = computed(() => "rail-kinds-" + props.storageKey.replace(/[^a-z0-9]+/gi, "-"));
</script>

<template>
  <div v-if="total" class="rail-kinds">
    <button type="button" class="rail-kinds-toggle" :aria-expanded="open" :aria-controls="id" @click="toggle">
      <span aria-hidden="true" class="rail-kinds-chev">{{ open ? "▾" : "▸" }}</span>{{ fmt(total) + (total === 1 ? " kind" : " kinds") }}
    </button>
    <div v-show="open" :id="id">
      <label v-if="total > 10" class="rail-kinds-filter"><span class="sr">Filter {{ label }}</span>
        <input v-model="query" type="search" :placeholder="'Filter kinds'" autocomplete="off" /></label>
      <nav :aria-label="label">
        <template v-for="g in shown" :key="g.title">
          <p v-if="shown.length > 1 || groups.length > 1" class="rail-kinds-group">{{ g.title }}</p>
          <ul>
            <li v-for="k in g.kinds" :key="k.kind"><a :href="k.href" :aria-current="k.kind === current ? 'page' : undefined" :data-empty="k.count ? undefined : ''">
              <span>{{ k.label }}</span><span class="count">{{ fmt(k.count) }}</span></a></li>
          </ul>
        </template>
        <p v-if="!shown.length" class="rail-kinds-none">No kind matches.</p>
      </nav>
    </div>
  </div>
</template>
