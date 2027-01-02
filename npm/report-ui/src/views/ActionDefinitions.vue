<script setup lang="ts">
import { computed } from "vue";
import type { ReportData } from "../types";
import { hrefTo } from "../lib/nav";
import { plural } from "../lib/words";

const props = defineProps<{data: ReportData; connected: boolean}>();
const ids = computed(() => props.data.kinds?.Action?.reserved ? props.data.catalog.Action ?? [] : []);
function field(id: string, key: string) {
  const value = props.data.entities?.[id]?.fields[key];
  return typeof value === "string" ? value : "";
}
</script>

<template>
  <section aria-labelledby="availability">
    <h3 id="availability">{{ connected ? "No requests offered here" : "Read-only report" }}</h3>
    <p v-if="connected">No action can be submitted here. Select a target in the catalog to check its available actions, or ask its owner about access.</p>
    <p v-else>No action can be submitted here. Open the running portal and select the target to check availability and permissions.</p>
    <template v-if="ids.length">
      <p>These {{ plural(ids.length,"definition") }} describe actions. Listing a definition grants no access. Ask the owner for the portal link if needed.</p>
      <ul>
        <li v-for="id in ids.slice(0,8)" :key="id">
          <a :href="hrefTo('entity/' + encodeURIComponent(id))">{{ field(id,"name") || id }}</a>
          <p>{{ field(id,"description") }}</p>
          <p v-if="field(id,'owner')">Owner · <a v-if="data.entities?.[field(id,'owner')]" :href="hrefTo('entity/' + encodeURIComponent(field(id,'owner')))">{{ field(id,"owner") }}</a><template v-else>{{ field(id,"owner") }}</template></p>
          <p v-if="field(id,'portal')">Ask the operator of the {{ field(id,"portal") }} portal about access.</p>
        </li>
      </ul>
      <a :href="hrefTo('catalog/Action')">Browse all definitions →</a>
    </template>
    <p v-else>No action definitions are visible in this inventory. Other portals or users may have different options.</p>
  </section>
</template>

<style scoped>
section { overflow-wrap:anywhere; max-width:65ch; }
h3 { font-size:22px; color:var(--fg); text-transform:none; letter-spacing:-.02em; }
ul { list-style:none; padding:0; }
li { padding:14px 0; border-top:1px solid var(--line); }
p { margin:6px 0 14px; }
a { display:inline-block; min-height:28px; font-weight:600; }
</style>
