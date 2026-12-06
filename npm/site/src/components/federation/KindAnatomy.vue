<script setup lang="ts">
import { computed } from 'vue';
import { MEANINGS, palette, teamTitle, type Result, type View } from '../../lib/federation';

/** One card per word in a view: the base fields and each extension namespace, by owner. */
const props = defineProps<{ result: Result; view: View }>();
const color = computed(() => palette(props.result));
interface Band { label: string; owner?: string; fields: Record<string, string>; sources: string[]; aliases?: string[]; clash?: boolean }
const cards = computed(() =>
  Object.entries(props.view.terms).map(([name, term]) => {
    const bands: Band[] = [];
    const base = new Map<string, Band>();
    for (const u of term.uses) {
      const key = u.owner ?? '';
      const b = base.get(key) ?? { label: 'base', owner: u.owner, fields: {}, sources: [], aliases: [] };
      Object.assign(b.fields, u.fields);
      b.sources.push(u.source || 'self');
      if (u.kind !== name && !b.aliases!.includes(u.kind)) b.aliases!.push(u.kind);
      base.set(key, b);
    }
    bands.push(...base.values());
    const ns = new Map<string, Band[]>();
    for (const u of term.uses) {
      for (const [n, use] of Object.entries(u.namespaces)) {
        const list = ns.get(n) ?? [];
        let b = list.find((x) => x.owner === use.owner);
        if (!b) { b = { label: n, owner: use.owner, fields: {}, sources: [] }; list.push(b); }
        Object.assign(b.fields, use.fields);
        b.sources.push(u.source || 'self');
        ns.set(n, list);
      }
    }
    for (const list of ns.values()) {
      for (const b of list) { b.clash = list.length > 1; bands.push(b); }
    }
    return { name, term, bands, namespaces: ns.size };
  }).sort((a, b) => b.namespaces - a.namespaces || a.name.localeCompare(b.name)));
</script>

<template>
  <div class="fed-grid" style="grid-template-columns: 1fr;">
    <article v-for="c in cards" :key="c.name" class="fed-kind">
      <header>
        <strong>{{ c.name }}</strong>
        <span class="fed-meaning" :data-m="c.term.meaning" :title="MEANINGS[c.term.meaning]?.help">{{ MEANINGS[c.term.meaning]?.label ?? c.term.meaning }}</span>
        <span class="fed-muted">{{ MEANINGS[c.term.meaning]?.help }}</span>
        <span v-if="c.term.steward" class="fed-chip" :data-c="color(c.term.steward)">steward: {{ teamTitle(result, c.term.steward) }}</span>
      </header>
      <div v-for="(b, i) in c.bands" :key="i" class="fed-band" :data-c="color(b.owner)">
        <div>
          <div class="ns">{{ b.label === 'base' ? c.name : `${b.label}.*` }}</div>
          <div class="fed-muted">
            {{ b.label === 'base' ? 'identity and base fields' : 'extension namespace' }}
            <span v-if="b.clash" class="fed-status" data-s="error"> · ✗ two owners</span>
          </div>
        </div>
        <div style="display: grid; gap: .3rem;">
          <div class="fed-chips">
            <span class="fed-chip" :data-c="color(b.owner)">{{ teamTitle(result, b.owner) }}</span>
            <span class="fed-muted">in {{ [...new Set(b.sources)].join(', ') }}</span>
            <span v-if="b.aliases?.length" class="fed-muted">· called {{ b.aliases.join(', ') }} there</span>
          </div>
          <div class="fields">
            <span v-for="(ty, f) in b.fields" :key="f">{{ b.label === 'base' ? f : `${b.label}.${f}` }} <em>{{ ty }}</em></span>
            <span v-if="!Object.keys(b.fields).length" class="fed-muted">no fields</span>
          </div>
        </div>
      </div>
    </article>
  </div>
</template>
