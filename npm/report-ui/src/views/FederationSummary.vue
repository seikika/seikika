<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type { CatalogReport } from "../types";
import type { Query } from "../lib/routes";
import { hrefTo } from "../lib/nav";
import { lineage } from "../lib/explore";
import { practices, searchPractices, states } from "../lib/practices";

const props = defineProps<{ data: CatalogReport; query?: Query }>();
const groups = computed(() => practices(props.data));
const filtered = computed(() => searchPractices(groups.value, props.query?.filter || ""));
const sources = computed(() => Object.entries(props.data.sources ?? {}).filter(([key, s]) =>
  !s.repository && !s.local && (!props.query?.scope || key === props.query.scope ||
    (props.query.scope !== "local" && lineage(props.data, key).includes(props.query.scope)))).map(([, s]) => s));
const missing = computed(() => sources.value.filter(s => s.error).length);
const active = computed(() => props.query?.card && filtered.value.find(g =>
  g.key === props.query?.rule && g.items.some(item => item.card === props.query?.card)) || undefined);
const labels = { pass: "Passed", fail: "Failed", unknown: "Unknown", skipped: "Not evaluated" };
const search = ref(props.query?.card ? "" : props.query?.filter || "");
const input = ref<HTMLInputElement>();
const state = ref("");
const field = ref("");
const value = ref("");
const page = ref(0);
const size = 20;
const limit = ref(size);
const overview = (params: Record<string, string> = {}) =>
  hrefTo("overview?" + new URLSearchParams({ view: "practices", scope: props.query?.scope || "", ...params }));
const include = (text: string) => text.toLowerCase().includes(search.value.toLowerCase().trim());
const choices = computed(() => searchPractices(groups.value, search.value));
const rows = computed(() => active.value?.items ?? []);
// Low-cardinality attributes come from each source, without an ecosystem-specific registry.
const facets = computed(() => {
  const values = new Map<string, Set<string>>();
  for (const row of rows.value) for (const [key, v] of Object.entries(row.fields)) {
    if (typeof v !== "string" || !v || v.length > 50) continue;
    if (!values.has(key)) values.set(key, new Set());
    const options = values.get(key)!;
    if (options.size <= 24) options.add(v);
  }
  return new Map([...values].filter(([, set]) => set.size > 1 && set.size <= 24));
});
const matches = computed(() => rows.value.filter(row =>
  (!state.value || state.value === row.state) &&
  (!value.value || row.fields[field.value] === value.value) &&
  (!search.value || include([row.label, row.publisher, ...Object.values(row.fields), ...row.evidence].join(" ")))));
const visibleSources = computed(() => new Set(matches.value.map(row => row.source)).size);
const tally = computed(() => states.map(key => ({ key, n: matches.value.filter(row => row.state === key).length })));
const rowsShown = computed(() => matches.value.slice(page.value * size, (page.value + 1) * size));
watch(() => [props.query?.card, props.query?.rule, props.query?.scope, props.query?.filter], () => {
  search.value = props.query?.card ? "" : props.query?.filter || "";
  state.value = field.value = value.value = "";
  page.value = 0;
});
watch(field, () => { value.value = ""; });
watch([search, state, field, value], () => { page.value = 0; limit.value = size; });
function openCheck(card: string, rule: string) {
  const filter = search.value.trim();
  return overview({ card, rule, ...(filter ? { filter } : {}) });
}
function clear() {
  search.value = "";
  input.value?.focus();
}
function sections(fields: Record<string, unknown>) {
  return Object.entries(fields).filter(([, v]) => v != null && v !== "" && (!Array.isArray(v) || v.length));
}
function lines(value: unknown) {
  const values = Array.isArray(value) ? value : [value];
  return values.map(v => typeof v === "string" ? v : JSON.stringify(v));
}
</script>

<template>
  <section class="view comparison">
    <div class="tools">
      <a v-if="query?.card" :href="overview(query.filter ? { filter: query.filter } : {})">All published checks</a>
      <a :href="overview({ view: 'full' })">Full overview</a>
    </div>
    <template v-if="!query?.card">
      <h2>Compare published checks</h2>
      <div class="metrics">
        <div><strong>{{ sources.length }}</strong> linked {{ sources.length === 1 ? 'publication' : 'publications' }}</div>
        <div><strong>{{ groups.length }}</strong> {{ groups.length === 1 ? 'check' : 'checks' }} with results</div>
        <div v-if="missing"><strong>{{ missing }}</strong> unavailable</div>
      </div>
      <p>Each bar counts results for a shared rule definition. Open a check to inspect the source.
        “Not evaluated” can mean missing evidence or a scope exclusion.</p>
    </template>
    <template v-else-if="active">
      <h2>{{ active.title }}</h2>
      <p v-if="query?.filter">From search “{{ query.filter }}” ·
        <a :href="overview({ card: active.items[0].card, rule: active.key })">Show whole check</a>
      </p>
      <p>{{ active.description }} {{ active.why }}</p>
      <p v-if="active.rule.fix"><b>If this fails</b> · {{ active.rule.fix }}</p>
      <details><summary>How this is checked</summary>
        <p v-if="active.when">Applies when <code>{{ active.when }}</code></p>
        <p>Rule <code>{{ active.rule.check }}</code></p>
      </details>
    </template>
    <p v-else role="status">This check has no results in this scope.</p>
    <div class="tools">
      <label>Search {{ active ? "subjects and evidence" : "checks and sources" }}
        <input ref="input" v-model="search" type="search" />
      </label>
      <button v-if="search" type="button" @click="clear">Clear search</button>
      <template v-if="active">
        <label>Result<select v-model="state"><option value="">All results</option>
          <option v-for="s in states" :key="s" :value="s">{{ labels[s] }} ({{ active.counts[s] }})</option>
        </select></label>
        <label v-if="facets.size">Filter by<select v-model="field"><option value="">All fields</option>
          <option v-for="key in facets.keys()" :key="key">{{ key }}</option>
        </select></label>
        <label v-if="field">Value<select v-model="value"><option value="">Any value</option>
          <option v-for="v in facets.get(field)" :key="v">{{ v }}</option>
        </select></label>
      </template>
    </div>
    <template v-if="!query?.card">
      <p role="status">{{ choices.length }} of {{ groups.length }} checks</p>
      <a v-for="g in choices.slice(0, limit)" :key="JSON.stringify([g.items[0].card,g.key])"
         class="practice" :href="openCheck(g.items[0].card, g.key)">
        <div><b>{{ g.title }}</b><small>{{ g.kind }} · {{ g.publishers.size === 1 ? g.items[0].publisher : g.publishers.size + ' sources' }}</small></div>
        <div>
          <span class="bar" aria-hidden="true"><i v-for="s in states" :key="s" :class="s" :style="{flex:g.counts[s]}" /></span>
          <span class="legend"><span v-for="s in states" :key="s"><i :class="s" />{{ g.counts[s] }} {{ labels[s] }}</span></span>
        </div>
      </a>
      <button v-if="limit < choices.length" @click="limit += size">More checks</button>
    </template>
    <template v-else-if="active">
      <p role="status">{{ matches.length }} of {{ rows.length }} {{ rows.length === 1 ? 'result' : 'results' }} · {{ visibleSources }} {{ visibleSources === 1 ? 'source' : 'sources' }}</p>
      <div v-if="matches.length" class="legend"><span v-for="s in tally" :key="s.key"><i :class="s.key" />{{ s.n }} {{ labels[s.key] }}</span></div>
      <article v-for="r in rowsShown" :key="JSON.stringify([r.card,r.id])">
        <div class="subject">
          <a :href="hrefTo('entity/'+encodeURIComponent(r.id))">{{ r.label }}</a>
          <span><i :class="r.state" />{{ labels[r.state] }}</span>
        </div>
        <small>{{ r.publisher }}</small>
        <p v-if="r.state === 'skipped'">The publisher skipped this check. Inspect applicability and missing inputs.</p>
        <div class="links">
          <a :href="hrefTo('scorecard/'+encodeURIComponent(r.card))">Source scorecard</a>
          <a :href="overview({source:r.source})">Publication details</a>
        </div>
        <details>
          <summary>Evidence and source fields</summary>
          <p v-if="!r.evidence.length && !Object.keys(r.fields).length">The source supplied no separate rule evidence.</p>
          <p v-for="(v,i) in r.evidence" :key="i">{{ v }}</p>
          <dl v-for="[key, v] in sections(r.fields)" :key="key"><dt>{{ key }}</dt>
            <dd v-for="(line,i) in lines(v)" :key="i">
              <a v-if="/^https:\/\/[^\s]+$/.test(line)" :href="line" rel="noreferrer">{{ line }}</a>
              <template v-else>{{ line }}</template>
            </dd>
          </dl>
        </details>
      </article>
      <div v-if="matches.length > size" class="tools">
        <button :disabled="!page" @click="page--">Previous</button>
        <span>Page {{ page + 1 }} of {{ Math.ceil(matches.length / size) }}</span>
        <button :disabled="(page + 1) * size >= matches.length" @click="page++">Next</button>
      </div>
    </template>
  </section>
</template>

<style scoped>
.comparison{max-width:68rem;min-width:0;overflow-wrap:anywhere;line-height:1.5}
h2{margin:.4em 0;font-size:clamp(1.35rem,3vw,2rem);letter-spacing:-.025em}
.metrics,.tools,.links,.legend,.subject{display:flex;flex-wrap:wrap;align-items:center;gap:.6rem 1.2rem}
.metrics{margin-block:1rem}.metrics div{display:grid;padding:.9rem 1.2rem;border-inline-start:3px solid var(--color-link,#16786f);background:var(--color-bg)}
strong{font-size:1.8rem;line-height:1.2;font-variant-numeric:tabular-nums}
.tools{align-items:end;margin-block:1rem}.tools label{display:grid;gap:.25rem;max-width:100%;font-weight:600}
.tools :is(input,select,button),button{font:inherit;font-weight:400;color:inherit;min-width:0;max-width:100%;border:1px solid var(--color-muted);border-radius:6px;padding:.55rem;background:var(--color-bg)}
button,summary{cursor:pointer}button:disabled{opacity:.6;cursor:default}
.practice,article{display:block;padding:1rem 0;border-top:1px solid var(--color-border,#d2d6d4)}
.practice{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,19rem),1fr));gap:.65rem 1.5rem;align-items:center;text-decoration:none}
.practice:hover b{text-decoration:underline}
small,.legend{display:block;color:var(--color-muted);font-size:.875rem}
.legend{display:flex;gap:.35rem .8rem;font-variant-numeric:tabular-nums}
.bar{display:flex;height:.65rem;margin-bottom:.5rem;border-radius:5px;overflow:hidden}
.bar i{width:0}i{display:inline-block}.legend i,.subject i{height:.65rem;width:.65rem;border-radius:2px;margin-right:.35rem}
.pass{background:#147a63}.fail{background:#c34c37}.unknown{background:#bc8414}.skipped{background:#929ca6}
.subject{justify-content:space-between;font-weight:600}.links{margin-block:.5rem}
summary,dt{font-weight:600}dl{margin:.6rem 0}dd{margin:0 0 .4rem}
code{white-space:pre-wrap}
</style>
