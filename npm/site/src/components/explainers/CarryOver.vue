<script setup lang="ts">
import { computed, ref } from 'vue';
import guide from '../../../.generated/backstage-move.json';
import { inEdition } from '../../lib/explainers';

/** Which of a team's Backstage features arrive in Seikika. The rows are the migration guide's own table. */
const props = defineProps<{ /** Astro's BASE_URL. */ base: string }>();
type Part = { text: string; href?: string; code?: boolean };
type Row = { id: number; what: Part[]; answer: Part[]; verdict: string; detail: Part[] };
const rows = guide.rows as Row[];
const plain = (parts: Part[]) => parts.map(p => p.text).join('');
const groups = [
  { verdict: 'none', title: 'Does not carry over' },
  { verdict: 'work', title: 'Carries over if you do something' },
  { verdict: 'next', title: 'Only in the Next edition' },
  { verdict: 'arrives', title: 'Arrives with the import' },
];
// Start with what most catalogs hold, so the answer is never empty. The rows are found by their words in the guide.
const usual = /^(Components|Groups|Annotations|Permission policy|Sign-in|TechDocs)/;
const used = ref(rows.filter(r => usual.test(plain(r.what))).map(r => r.id));
const answer = computed(() => groups.map(g => ({ ...g, rows: rows.filter(r => r.verdict === g.verdict && used.value.includes(r.id)) })).filter(g => g.rows.length));
const summary = computed(() => used.value.length + ' picked. ' + answer.value.map(g => g.title + ': ' + g.rows.length).join('. '));
</script>

<template>
  <section class="explainer not-content" aria-label="Carry-over checklist">
    <fieldset>
      <legend>Pick what your teams use in Backstage</legend>
      <label v-for="r in rows" :key="r.id"><input v-model="used" type="checkbox" :value="r.id"><span>{{ plain(r.what) }}</span></label>
    </fieldset>
    <p class="count" role="status">{{ summary }}</p>
    <div v-for="g in answer" :key="g.verdict" class="group" :data-verdict="g.verdict">
      <h3>{{ g.title }}</h3>
      <ul>
        <li v-for="r in g.rows" :key="r.id"><strong>{{ plain(r.what) }}</strong>
          <span><template v-for="(p, i) in r.detail" :key="i"><a v-if="p.href" :href="inEdition(p.href, props.base)">{{ p.text }}</a><code v-else-if="p.code">{{ p.text }}</code><template v-else>{{ p.text }}</template></template></span>
        </li>
      </ul>
    </div>
  </section>
</template>

<style src="./explainer.css"></style>
<style scoped>
.count { margin: 1rem 0 0; font-weight: 600; }
.group { margin: 1.25rem 0 0; }
h3 { margin: 0; padding-bottom: .4rem; border-bottom: 3px solid var(--mark); font-size: 1.1rem; }
.group[data-verdict="none"] { --mark: var(--color-danger); }
.group[data-verdict="work"] { --mark: var(--color-warning); }
.group[data-verdict="next"] { --mark: var(--color-accent); }
.group[data-verdict="arrives"] { --mark: var(--color-success); }
ul { margin: 0; padding: 0; list-style: none; }
li { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 2fr); gap: .15rem 1.25rem; margin: 0; padding: .7rem 0; border-bottom: 1px solid var(--color-line-strong); }
code { font-size: .9em; overflow-wrap: anywhere; }
@media (max-width: 40rem) { li { grid-template-columns: minmax(0, 1fr); } }
</style>
