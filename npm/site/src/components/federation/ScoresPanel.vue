<script setup lang="ts">
import { computed, ref } from 'vue';
import { palette, teamTitle, type Result, type ScoreRow, type View } from '../../lib/federation';

/** Every scorecard in a view, by owner and source, and the merged catalog scored by all of them. */
const props = defineProps<{ result: Result; view: View }>();
const color = computed(() => palette(props.result));
const covers = (row: ScoreRow, term: string) => row.terms?.includes(term) ?? row.term === term;
const terms = computed(() => Object.keys(props.view.catalog).filter((t) => props.view.scores.some((s) => covers(s, t))));
const picked = ref('');
const term = computed(() => (terms.value.includes(picked.value) ? picked.value : terms.value[0] ?? ''));
const columns = computed(() => props.view.scores.filter((s) => covers(s, term.value)));
const entities = computed(() => Object.keys(props.view.catalog[term.value] ?? {}));
const segments = (s: (typeof props.view.scores)[number]) => {
  const named = ['bronze', 'silver', 'gold'];
  const parts = s.levels.map((l, i) => ({ l, key: named.includes(l) ? l : `l${Math.min(i, 3)}`, n: s.byLevel[l] ?? 0 }));
  parts.unshift({ l: 'none', key: 'none', n: s.byLevel.none ?? 0 });
  return parts.filter((p) => p.n > 0).map((p) => ({ ...p, w: s.scored ? (100 * p.n) / s.scored : 0 }));
};
</script>

<template>
  <div class="fed-stack">
    <section>
      <h4>Standards in this view</h4>
      <div class="fed-scroll" tabindex="0">
        <table>
          <thead><tr><th scope="col">Scorecard</th><th scope="col">Owner</th><th scope="col">Run in</th><th scope="col">Scores</th><th scope="col">Meeting a level</th></tr></thead>
          <tbody>
            <tr v-for="s in view.scores" :key="s.source + s.scorecard">
              <td><code>{{ s.scorecard }}</code><div class="fed-muted">on {{ s.trait ? s.terms?.join(', ') : s.term }}</div></td>
              <td><span class="fed-chip" :data-c="color(s.owner)">{{ teamTitle(result, s.owner) }}</span></td>
              <td>{{ s.source }}</td>
              <td>
                <div class="fed-bar" role="img" :aria-label="segments(s).map((p) => `${p.n} ${p.l}`).join(', ') || 'nothing scored'">
                  <span v-for="p in segments(s)" :key="p.l" :data-l="p.key" :style="{ width: `${p.w}%` }" :title="`${p.n} ${p.l}`" />
                </div>
                <div class="fed-muted">{{ segments(s).map((p) => `${p.n} ${p.l}`).join(' · ') || 'nothing in scope' }}</div>
              </td>
              <td>{{ s.passing }} / {{ s.scored }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
    <section v-if="terms.length">
      <h4>
        One catalog, every owner's standard
        <label v-if="terms.length > 1" class="fed-muted" style="font-weight: 400; margin-left: .5rem;">
          for <select v-model="picked" :aria-label="'Catalog term'">
            <option v-for="t in terms" :key="t" :value="t">{{ t }}</option>
          </select>
        </label>
      </h4>
      <div class="fed-scroll" tabindex="0">
        <table>
          <thead>
            <tr>
              <th scope="col">{{ term }}</th>
              <th v-for="c in columns" :key="c.source + c.scorecard" scope="col">
                <span class="fed-chip" :data-c="color(c.owner)">{{ c.scorecard }}</span>
                <div class="fed-muted">{{ c.source }}</div>
              </th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="id in entities" :key="id">
              <th scope="row"><code>{{ id }}</code></th>
              <td v-for="c in columns" :key="c.source + c.scorecard">
                <span v-if="c.results[id]" class="fed-level" :data-l="c.results[id]">{{ c.results[id] }}</span>
                <span v-else class="fed-muted" :title="`${c.source} doesn't see this entity`" :aria-label="`not in ${c.source}`">—</span>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
  </div>
</template>
