<script setup lang="ts">
/**
 * One side of the catalog's kinds, under its Catalog item in the rail. The Catalog item itself is the
 * disclosure: a chevron at the end of its row opens and closes the list of kinds by group, each with
 * its entity count. The list says how many kinds there are only when it is long enough to filter.
 * It opens by itself while the reader is in that side's catalog, and otherwise keeps the reader's
 * choice, starting from `defaultOpen`.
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
  /** Whether the list starts open before the reader chooses: the work's catalog does, the meta-catalog doesn't. */
  defaultOpen?: boolean;
}>();

/** More kinds than this get a filter and a count; fewer are easy to scan and count by eye. */
const LONG = 10;
const total = computed(() => props.groups.reduce((n, g) => n + g.kinds.length, 0));
function saved() {
  try {
    const value = localStorage.getItem(props.storageKey);
    return value === null ? Boolean(props.defaultOpen) : value === "open";
  } catch { return Boolean(props.defaultOpen); }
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
  <div v-if="total" class="rail-kinds" :data-open="open ? '' : undefined">
    <button type="button" class="rail-kinds-toggle" :aria-expanded="open" :aria-controls="id"
      :aria-label="(open ? 'Hide ' : 'Show ') + label" :title="(open ? 'Hide ' : 'Show ') + label" @click="toggle">
      <svg class="rail-kinds-chev" width="12" height="12" viewBox="0 0 12 12" aria-hidden="true" focusable="false"><path d="M4 2.5 7.5 6 4 9.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" /></svg>
    </button>
    <div v-show="open" :id="id" class="rail-kinds-body">
      <label v-if="total > LONG" class="rail-kinds-filter"><span class="sr">Filter {{ label }}</span>
        <input v-model="query" type="search" :placeholder="'Filter ' + fmt(total) + ' kinds'" autocomplete="off" /></label>
      <nav :aria-label="label">
        <template v-for="g in shown" :key="g.title">
          <p v-if="shown.length > 1 || groups.length > 1" class="rail-kinds-group">{{ g.title }}</p>
          <ul>
            <li v-for="k in g.kinds" :key="k.kind"><a :href="k.href" :aria-current="k.kind === current ? 'page' : undefined" :data-empty="k.count ? undefined : ''">
              <span>{{ k.label }}</span>{{ " " }}<span class="count">{{ fmt(k.count) }}</span></a></li>
          </ul>
        </template>
        <p v-if="!shown.length" class="rail-kinds-none">No kind matches.</p>
      </nav>
    </div>
  </div>
</template>
