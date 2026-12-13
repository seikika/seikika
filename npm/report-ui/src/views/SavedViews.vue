<script setup lang="ts">
import { ref, watch } from "vue";
import { currentRoute, hrefTo, routingMode } from "../lib/nav";
import { savedViews, type SavedView } from "../lib/portfolio";

const props = defineProps<{ storage: string; page: string }>();
const views = ref<SavedView[]>([]);
const title = ref("");
const notice = ref("");
const share = ref("");
watch(() => props.storage, key => {
  views.value = [];
  share.value = notice.value = title.value = "";
  try { views.value = savedViews(localStorage.getItem(key)); }
  catch { notice.value = "Device storage unavailable. Keep this tab open or copy the link."; }
}, { immediate: true });
watch(() => props.page, () => { share.value = notice.value = ""; });
function update(next: SavedView[], message: string) {
  views.value = next;
  try {
    localStorage.setItem(props.storage, JSON.stringify(next));
    notice.value = message;
  } catch { notice.value = "Changed only in this tab. Device storage unavailable."; }
}
function save() {
  const route = currentRoute().slice(1) || "overview";
  const entry = { title: title.value.trim(), route };
  if (!savedViews(JSON.stringify([entry])).length) {
    notice.value = "Give this report view a name. Action pages cannot be saved.";
    return;
  }
  if (views.value.length >= 24) { notice.value = "Remove a view before adding another."; return; }
  if (views.value.some(v => v.title === entry.title)) { notice.value = "That name is already taken."; return; }
  update([entry, ...views.value], "Saved on this device.");
  title.value = "";
}
function showLink() {
  share.value = hrefTo(currentRoute().slice(1) || "overview");
  if (location.protocol !== "file:") share.value = new URL(share.value, routingMode() === "hash" ? location.origin + location.pathname : location.origin).href;
}
</script>

<template>
  <details class="saved" @toggle="share = ''">
    <summary>Saved views ({{ views.length }}) · Save or share this view</summary>
    <p>Names and addresses stay in this browser. Only the page and filters in its address reopen. Other searches and expanded rows reset. It opens the recipient’s copy of the data. Check for sensitive search terms first.</p>
    <form @submit.prevent="save">
      <input v-model="title" aria-label="View name" maxlength="64" placeholder="Weekly review" required />
      <button class="sk-button">Save view</button>
      <button type="button" class="sk-button" @click="showLink">Show link</button>
    </form>
    <label v-if="share">Copy this link <input aria-label="View link" :value="share" readonly @focus="($event.target as HTMLInputElement).select()" />
      <span v-if="share.startsWith('#')">Append this fragment to the same report file.</span>
    </label>
    <p role="status">{{ notice }}</p>
    <div v-for="(v, i) in views" :key="v.title">
      <a :href="hrefTo(v.route)">{{ v.title }}</a>
      <button type="button" class="sk-button" :aria-label="'Remove ' + v.title" @click="update(views.filter((_, j) => j !== i), 'View removed.')">Remove</button>
    </div>
  </details>
</template>

<style scoped>
.saved { font-size:14px; margin-bottom:10px; overflow-wrap:anywhere }
summary { cursor:pointer; padding:5px 0; font-weight:600 }
form, .saved div { display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin:8px 0 }
input { width: min(100%, 23rem); padding:8px; border-radius:6px; border:1px solid var(--muted); color:inherit; background:transparent }
@media print { .saved { display:none } }
</style>
