<script setup lang="ts">
/**
 * Follow a question from a document to the relevant parts of an unfamiliar codebase.
 * @pageId overview.guide
 * @audience contributor
 * @task locate-implementation
 * @alternative catalog - The catalog starts with a known record or type.
 */
import { computed } from "vue";
import type { CatalogReport } from "../types";
import { catalogEntityPath, type Query } from "../lib/routes";
import { browse, guideHref, inventory, pathOverlap, scopedHref } from "../lib/guide";
import { kindDescription, kindGroupsOf, kindTitle } from "../lib/kinds";
import { entityMapHref } from "../lib/entity-connections";
import { sourceLabel } from "../lib/federation";
import { fmt, plural } from "../lib/words";
import GuideFilter from "./GuideFilter.vue";
import ItemChecks from "./ItemChecks.vue";
import ReadingPath from "./ReadingPath.vue";
import UnitFileNote from "./UnitFileNote.vue";
import UnitGuide from "./UnitGuide.vue";

const props = defineProps<{ data: CatalogReport; query: Query }>();
const entries = computed(() => inventory(props.data));
const excluded = computed(() => Object.values(props.data.catalog).reduce((n,ids) => n+ids.length,0) - entries.value.length);
const counts = computed(() => {
  const result = new Map<string,number>();
  for (const row of entries.value) result.set(row.kind,(result.get(row.kind) ?? 0) + 1);
  return result;
});
const groups = computed(() => kindGroupsOf(props.data).map(group =>
  ({...group,kinds:group.kinds.filter(k => counts.value.has(k))})).filter(g => g.kinds.length));
const hasPaths = computed(() => entries.value.some(e => e.path));
const results = computed(() => browse(entries.value,props.query));
const filtering = computed(() => Boolean(props.query.q || props.query.group || props.query.focus));
const overlap = computed(() => !filtering.value && pathOverlap(results.value.rows));
const pageSize = 12;
const pages = computed(() => Math.ceil(results.value.rows.length / pageSize));
const page = computed(() => Math.max(1,Math.min(pages.value,Math.floor(Number(props.query.page)) || 1)));
const rows = computed(() => results.value.rows.slice((page.value-1)*pageSize,page.value*pageSize));
const link = (changes: Query = {}) => guideHref("guide",props.query,changes);
function refine(changes: Query) {
  const {q,focus,group} = props.query;
  return link({q,focus,group,...changes});
}
const folder = (name: string) => refine({focus:[props.query.focus,name].filter(Boolean).join("/")});
const detail = (id: string) => scopedHref(catalogEntityPath(props.data,id),props.query.scope);
const hasActions = computed(() => new Set(props.data.actions?.flatMap(action => action.entities)));
</script>

<template>
  <section class="guide" aria-labelledby="inside">
    <header>
      <h2 id="inside">Inside {{ data.portal }}</h2>
      <p v-if="!filtering && hasPaths">Search by topic to find documents and source paths together. Open a record for details and checks.</p>
      <p v-else-if="!filtering">Find a record by name or description. Open it for details, checks and available actions.</p>
      <GuideFilter view="guide" :query="query" :label="hasPaths ? 'Find a topic, name or path' : 'Find a name or description'" />
    </header>
    <ReadingPath v-if="!filtering" :data="data" :entries="entries" :scope="query.scope" />
    <p v-if="overlap" class="overlap"><strong>Counts overlap.</strong> <a :href="link({group:overlap.first})">{{ kindTitle(data,overlap.first) }}</a> covers {{ plural(overlap.size,'path') }}.
      <a :href="link({group:overlap.second})">{{ kindTitle(data,overlap.second) }}</a> covers {{ fmt(overlap.other) }}.
      They share {{ plural(overlap.shared,'path') }}. Each check can cover a different set of files.</p>
    <UnitGuide v-if="!filtering" :data="data" :entries="entries" :query="query" />
    <div class="layout">
      <aside aria-label="Inventory by area">
        <h3>Explore by area</h3>
        <a v-if="filtering" :href="link()">Clear all filters</a>
        <details v-for="(g,i) in groups" :key="g.name" :open="query.group ? g.kinds.includes(query.group) : i === 0 && groups.length < 10">
          <summary>{{ g.title }}</summary>
          <p v-if="g.description">{{ g.description }}</p>
          <div v-for="kind in g.kinds" :key="kind">
            <a :href="refine({group:query.group === kind ? undefined : kind})" :aria-current="query.group === kind ? 'true' : undefined">
            {{ kindTitle(data,kind) }} <span>{{ fmt(counts.get(kind)) }}</span>
            </a>
            <p v-if="kindDescription(data,kind)">{{ kindDescription(data,kind) }}</p>
          </div>
        </details>
        <p>Totals count records of each type before filtering. <template v-if="hasPaths">Several checks can describe the same path.</template></p>
        <a :href="scopedHref('catalog',query.scope)">Open full catalog →</a>
      </aside>
      <div class="places">
        <h3 v-if="query.group">{{ kindTitle(data,query.group) }}
          <a :href="refine({group:undefined})">All types</a>
        </h3>
        <p v-if="query.group && counts.has(query.group)">{{ kindDescription(data,query.group) }}</p>
        <p v-if="query.focus">Within <strong>{{ query.focus }}/</strong> · <a :href="refine({focus:undefined})">All folders</a></p>
        <h3 aria-live="polite">{{ plural(results.records,"record") }}<template v-if="results.paths"> · {{ plural(results.paths,"distinct path") }}</template></h3>
        <p v-if="!filtering && excluded">This guide covers work records. Another {{ fmt(excluded) }} records describe standards and portal configuration. <a :href="scopedHref('catalog',query.scope)">See all types →</a></p>
        <UnitFileNote v-if="query.group === 'Unit'" :data="data" />
        <p v-if="results.records && hasPaths && !results.paths">No individual paths are listed for these records. Records at the repository root can still describe many files.</p>
        <p v-else-if="results.paths">Each source counts its own paths. Some records have no path. Shared paths don’t prove a dependency.</p>
        <details v-if="results.folders.length" :key="query.q" :open="!filtering">
          <summary>Browse folders · Share of {{ plural(results.paths,"path") }}</summary>
          <nav aria-label="Folders by distinct path count" class="folders">
            <a v-for="[name,n] in results.folders.slice(0,6)" :key="name" :href="folder(name)">
              {{ name }}/ <span>{{ fmt(n) }}</span>
              <i aria-hidden="true" :style="{width:100*n/results.paths+'%'}"></i>
            </a>
          </nav>
          <details v-if="results.folders.length>6">
            <summary>{{ results.folders.length-6 }} more {{ results.folders.length === 7 ? 'folder' : 'folders' }}</summary>
            <div class="folders"><a v-for="[name,n] in results.folders.slice(6)" :key="name" :href="folder(name)">{{ name }}/ <span>{{ fmt(n) }}</span></a></div>
          </details>
        </details>
        <p v-if="!rows.length">No visible records match. <a :href="link()">Start over</a> or <a :href="scopedHref('catalog',query.scope)">browse the catalog</a>.</p>
        <ul>
          <li v-for="group in rows" :key="group[0].id">
            <small v-if="data.sources">{{ sourceLabel(data,group[0].source) || data.portal }}</small>
            <strong>{{ group[0].path || group[0].label }}</strong>
            <div v-for="item in group" :key="item.id" class="record">
              <span v-if="item.path && item.path.split('/').at(-1) !== item.label">{{ item.label }}</span>
              <p v-if="item.description">{{ item.description }}</p>
              <div class="actions">
                <a :href="detail(item.id)">{{ kindTitle(data,item.kind) }} record →</a>
                <a v-if="data.entities?.[item.id]?.relations" :href="entityMapHref(item.id,query.scope)">Connections</a>
                <a v-if="hasActions.has(item.id)" :href="scopedHref('actions?entity=' + encodeURIComponent(item.id),query.scope)">Preview actions</a>
                <ItemChecks v-if="filtering" :id="item.id" compact :data="data" :scope="query.scope" />
              </div>
            </div>
          </li>
        </ul>
        <nav v-if="pages>1" aria-label="Inventory pages" class="actions">
          <a v-if="page>1" :href="refine({page:String(page-1)})">← Previous</a>
          Page {{ page }} of {{ pages }}
          <a v-if="page<pages" :href="refine({page:String(page+1)})">Next →</a>
        </nav>
      </div>
    </div>
  </section>
</template>

<style scoped>
.guide { overflow-wrap:anywhere; container-type:inline-size; }
header { margin-bottom:18px; }
.guide .overlap { padding:10px 16px; font-size:15px; color:var(--fg); border-inline-start:3px solid var(--line); }
.guide h2,.guide h3 { text-transform:none; letter-spacing:-.02em; line-height:1.2; color:var(--fg); }
h2 { font-size:clamp(22px,4cqi,36px); }
h3 { font-size:19px; }
p,small { color:var(--muted); font-size:14px; line-height:1.5; margin:.35rem 0 .75rem; }
.layout { display:grid; grid-template-columns:minmax(190px,28%) minmax(0,1fr); gap:24px; }
aside { min-width:0; }
aside details div p { margin:0 8px 12px; }
summary { cursor:pointer; font-weight:600; padding:10px 0; }
details,li { border-block-start:1px solid var(--line); }
aside details:first-of-type { margin-top:.7rem; }
a { min-height:28px; display:inline-flex; align-items:center; font-size:15px; }
aside a,.folders a { display:flex; justify-content:space-between; padding:.35rem .5rem; border-radius:6px; gap:8px; }
a[aria-current],aside a:hover { background:var(--color-tint); font-weight:650; }
a span { font-variant-numeric:tabular-nums; }
.folders { display:grid; grid-template-columns:repeat(auto-fit,minmax(min(150px,100%),1fr)); gap:7px; margin-bottom:1rem; }
.folders a { position:relative; border:1px solid var(--line); overflow:hidden; min-height:42px; }
.folders i { position:absolute; left:0; bottom:0; height:4px; background:currentColor; }
ul { padding:0; margin:1rem 0; list-style:none; }
li { padding:.8rem 0; }
li strong,small { display:block; }
.guide .record { padding-block:5px; }
.guide .actions a { min-height:36px; line-height:1.35; }
.actions { display:flex; gap:0 1rem; flex-wrap:wrap; align-items:center; }
@container (max-width:640px) { .layout { display:flex; flex-direction:column; } aside { order:2; } }
</style>
