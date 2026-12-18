<script setup lang="ts">
import { computed } from "vue";
import { guideHref, scopedHref, type Entry } from "../lib/guide";
import { catalogEntityPath, type Query } from "../lib/routes";
import { entityMapHref } from "../lib/entity-connections";
import type { CatalogReport } from "../types";
import { plural } from "../lib/words";

const props = defineProps<{ data: CatalogReport; entries: Entry[]; query: Query }>();
const fields = (id: string) => props.data.entities?.[id]?.fields ?? {};
const detail = (id: string) => scopedHref(catalogEntityPath(props.data,id),props.query.scope);
const units = computed(() => {
  const languages = new Map(props.entries.filter(x => x.kind === "Language").map(x => [x.id,x]));
  const byId = new Map(props.entries.filter(x => x.kind === "Unit").map(x => [x.id,x]));
  return [...byId.values()].map(unit => {
    const f = fields(unit.id);
    const language = typeof f.primaryLanguage === "string" ? languages.get(f.primaryLanguage) : undefined;
    return {unit,language,rank:!f.parent ? 0 : f.path === "." ? 1 : 2,manifest:typeof f.manifest === "string" && f.manifest !== "." ? f.manifest : "",
      parent:typeof f.parent === "string" ? byId.get(f.parent) : undefined};
  }).sort((a,b) => a.rank-b.rank || a.unit.label.localeCompare(b.unit.label));
});
const lead = computed(() => units.value[0]?.language);
const files = computed(() => lead.value && fields(lead.value.id).files);
const docs = computed(() => props.entries.filter(e => e.kind === "Doc" && e.path)
  .sort((a,b) => Number(b.label.includes(" ")) - Number(a.label.includes(" ")) ||
    a.path.split("/").length - b.path.split("/").length));
</script>

<template>
  <section v-if="units.length || docs.length" class="landmarks" aria-label="Starting points">
    <div v-if="units.length">
      <h3>How the project fits together</h3>
      <p v-if="lead">Primary language of {{ units[0].unit.label }} · <a :href="detail(lead.id)">{{ lead.label }}</a>
        <template v-if="typeof files === 'number'"> · {{ plural(files,"file") }} in the language inventory</template>
      </p>
      <p v-if="units.some(row => row.parent)">Nested units can include the same files. Count each location once when estimating size.</p>
      <ol>
        <li v-for="{unit,language,parent,manifest} in units.slice(0,4)" :key="unit.id">
          <span v-if="parent">Within <a :href="detail(parent.id)">{{ parent.label }}</a> → </span>
          <a :href="detail(unit.id)">{{ unit.label }}</a>
          <small>{{ manifest }} <template v-if="language">· {{ language.label }}</template></small>
          <a v-if="data.entities?.[unit.id]?.relations" :href="entityMapHref(unit.id,query.scope)">Connections</a>
        </li>
      </ol>
      <a :href="guideHref('guide',query,{group:'Unit'})">All {{ plural(units.length,"unit") }} →</a>
    </div>
    <div v-if="docs.length">
      <h3>Read the project’s own words</h3>
      <p>Open a document record for its location and checks.</p>
      <ul>
        <li v-for="doc in docs.slice(0,4)" :key="doc.id"><a :href="detail(doc.id)">{{ doc.label }}</a></li>
      </ul>
      <a :href="guideHref('guide',query,{group:'Doc'})">Browse documents →</a>
    </div>
  </section>
</template>

<style scoped>
.landmarks { display:grid; grid-template-columns:repeat(auto-fit,minmax(min(19rem,100%),1fr)); gap:1rem; margin-bottom:24px; }
.landmarks>div { padding:1rem; border:1px solid var(--line); border-radius:12px; background:var(--color-tint); min-width:0; }
h3 { text-transform:none; letter-spacing:-.02em; color:var(--fg); font-size:18px; }
small,p { font-size:14px; color:var(--muted); }
ol,ul { padding:0; list-style:none; }
ol { border-inline-start:2px solid var(--line); padding-left:1rem; }
li { padding-block:4px; }
li small { margin-inline:6px; }
a { display:inline-block; min-width:24px; min-height:30px; max-width:100%; }
</style>
