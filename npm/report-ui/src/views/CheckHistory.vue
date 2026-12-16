<script setup lang="ts">
/**
 * Identify which checks changed between saved editions of one repository.
 * @pageId overview.history
 * @audience maintainer
 * @task track-change
 * @alternative overview - The overview describes the current snapshot.
 */
import { computed, ref } from "vue";
import { capture, changes, type CheckSnapshot } from "../lib/portfolio";
import type { CatalogReport } from "../types";
import { hrefTo } from "../lib/nav";
import { catalogEntityPath } from "../lib/routes";
import { labels } from "../lib/briefing";

const props = defineProps<{ data: CatalogReport }>();
const name = ref("");
const error = ref("");
const earlier = ref("");
const pick = ref("");
let reading = 0;
const page = ref(0);
const diff = ref<ReturnType<typeof changes>>();
const groups = computed(() => [...new Set(diff.value?.rows.map(r => r.change))]);
const rows = computed(() => diff.value?.rows.filter(r => !pick.value || r.change === pick.value) ?? []);
function download() {
  try {
    const source = capture(props.data, name.value);
    const link = document.createElement("a");
    link.href = URL.createObjectURL(new Blob([JSON.stringify(source)], {type:"application/json"}));
    link.download = "checks-" + name.value.replace(/[^a-zA-Z0-9_-]/g, "-") + ".json";
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 30000);
    error.value = "";
  } catch (e) { error.value = String(e); }
}
async function load(event: Event) {
  const target = event.target as HTMLInputElement;
  const file = target.files?.[0];
  if (!file) return;
  const request = ++reading;
  target.value = "";
  diff.value = undefined;
  page.value = 0;
  pick.value = error.value = "";
  try {
    if (file.size > 32 * 1024 * 1024) throw new Error("Choose a snapshot smaller than 32 MiB.");
    const prior: CheckSnapshot = JSON.parse(await file.text());
    if (request !== reading) return;
    diff.value = changes(prior, capture(props.data, "current"));
    earlier.value = prior.label;
  } catch (e) { if (request === reading) error.value = "Comparison unavailable. " + String(e); }
}
</script>
<template>
  <section class="history">
    <a :href="hrefTo('overview')">← Overview</a>
    <h2>Compare snapshots</h2>
    <p>{{ data.portal }} · Work checks only. Save a baseline today and open it in a later report. The file includes item IDs and rule definitions. Keep it with the project.</p>
    <form @submit.prevent="download">
      <label>Revision or date <input v-model.trim="name" placeholder="Release tag or commit" maxlength="100" required /></label>
      <button class="sk-button">Export snapshot</button>
    </form>
    <label>Earlier snapshot <input type="file" accept=".json" @change="load" /></label>
    <p role="alert">{{ error }}</p>
    <p v-if="!diff">No earlier measurement selected. A snapshot number alone cannot establish a trend. Campaigns can have their own recorded starting counts.</p>
    <template v-else>
      <h3>{{ earlier }} → current report</h3>
      <p>{{ diff.unchanged }} unchanged · {{ diff.rows.length }} differences. Only a direct switch between pass and fail on the same published rule counts as recovery or regression. Check the tool versions and collection scope separately.</p>
      <label>Change type <select v-model="pick" @change="page = 0"><option value="">All differences</option>
        <option v-for="g in groups" :key="g">{{ g }}</option></select></label>
      <p role="status">{{ rows.length }} matching differences</p>
      <article v-for="r in rows.slice(page * 25, page * 25 + 25)" :key="JSON.stringify([r.card,r.rule,r.id])">
        <b>{{ r.change }}</b> · {{ r.from ? labels[r.from] : 'Absent' }} → {{ r.to ? labels[r.to] : 'Absent' }}
        <div>{{ r.card }} / {{ r.rule }}</div>
        <a v-if="r.to" :href="hrefTo(catalogEntityPath(data,r.id))">{{ r.id }}</a><span v-else>{{ r.id }}</span>
      </article>
      <button v-if="page" class="sk-button" @click="page--">Previous 25</button>
      <button v-if="(page+1)*25 < rows.length" class="sk-button" @click="page++">Next 25</button>
    </template>
  </section>
</template>
<style scoped>
.history { overflow-wrap:anywhere; max-width:60rem }
form {display:flex;gap:10px;flex-wrap:wrap;align-items:end;margin-bottom:20px}
input,select {display:block;max-width:100%;padding:8px;color:inherit;background:transparent;border:1px solid var(--muted);border-radius:5px}
article {border-top:1px solid var(--line);padding:12px 0}
</style>
