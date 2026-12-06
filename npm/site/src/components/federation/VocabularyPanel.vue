<script setup lang="ts">
import { computed } from 'vue';
import { MEANINGS, palette, teamTitle, type Result, type View } from '../../lib/federation';

/** What each word means in a view, and what the operators should decide or fix. */
const props = defineProps<{ result: Result; view: View }>();
const color = computed(() => palette(props.result));
const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? '' : 's'}`;
const icon: Record<string, string> = { error: '✗', warning: '!', info: 'i' };
const counts = computed(() => ({
  error: props.view.findings.filter((f) => f.severity === 'error').length,
  warning: props.view.findings.filter((f) => f.severity === 'warning').length,
  info: props.view.findings.filter((f) => f.severity === 'info').length,
}));
</script>

<template>
  <div class="fed-stack">
    <section>
      <h4>Terms</h4>
      <div class="fed-scroll" tabindex="0">
        <table>
          <thead><tr><th scope="col">Word</th><th scope="col">Meaning here</th><th scope="col">Used by</th><th scope="col">Steward</th></tr></thead>
          <tbody>
            <tr v-for="(t, name) in view.terms" :key="name">
              <td><code>{{ name }}</code></td>
              <td><span class="fed-meaning" :data-m="t.meaning">{{ MEANINGS[t.meaning]?.label ?? t.meaning }}</span></td>
              <td>
                <div class="fed-chips">
                  <span v-for="u in t.uses" :key="u.source + u.kind" class="fed-chip" :data-c="color(u.owner)"
                    :title="`owned by ${teamTitle(result, u.owner)}`">{{ u.source || 'self' }}{{ u.kind !== name ? ` (${u.kind})` : '' }}</span>
                </div>
              </td>
              <td>{{ t.steward ? teamTitle(result, t.steward) : '—' }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
    <section>
      <h4>Findings <span class="fed-muted">{{ plural(counts.error, 'error') }} · {{ plural(counts.warning, 'warning') }} · {{ plural(counts.info, 'note') }}</span></h4>
      <p v-if="!view.findings.length" class="fed-muted">Nothing to decide: every word that meets another has an owner's decision behind it.</p>
      <ul class="fed-list">
        <li v-for="(f, i) in view.findings" :key="i">
          <div class="meta">
            <span class="fed-status" :data-s="f.severity">{{ icon[f.severity] }} {{ f.severity }}</span>
            <code>{{ f.code }}</code><code>{{ f.term }}</code>
          </div>
          <div>{{ f.message }}</div>
        </li>
      </ul>
      <p v-if="view.invalidSources.length" class="fed-muted">
        Left out of this view because they fail validation: {{ view.invalidSources.join(', ') }}.
      </p>
    </section>
  </div>
</template>
