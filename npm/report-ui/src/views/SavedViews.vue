<script setup lang="ts">
import { ref, watch } from "vue";
import { currentRoute, hrefTo, routingMode } from "../lib/nav";
import { savedViews, type SavedView } from "../lib/portfolio";

const props = defineProps<{ storage: string; page: string; sharing?: boolean }>();
const address = ref<HTMLTextAreaElement>();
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
watch(() => props.sharing, open => {
  if (open) {
    notice.value = "";
    showLink();
  }
}, { immediate:true });
async function copyLink() {
  const url = share.value;
  try {
    await navigator.clipboard.writeText(url);
    if (url === share.value) notice.value = "Link copied.";
  } catch {
    address.value?.focus();
    address.value?.select();
    notice.value = "Copy the selected address using your device’s copy command.";
  }
}
</script>

<template>
  <component :is="sharing ? 'div' : 'details'" class="saved" @toggle="share = ''">
    <summary v-if="!sharing">Saved views ({{ views.length }}) · Save or share this view</summary>
    <template v-if="sharing">
      <textarea ref="address" aria-label="View link" :value="share" readonly rows="3" @focus="address?.select()" />
      <p v-if="share.startsWith('#')">Append this fragment to the same report file.</p>
      <button type="button" class="sk-button" @click="copyLink">Copy link</button>
      <p role="status">{{ notice }}</p>
      <p>Only filters in the address reopen. Expanded rows reset.</p>
      <h3>Saved on this device ({{ views.length }})</h3>
    </template>
    <p v-else>Names and addresses stay in this browser. Only the page and filters in its address reopen. Other searches and expanded rows reset. It opens the recipient’s copy of the data. Check for sensitive search terms first.</p>
    <form @submit.prevent="save">
      <input v-model="title" aria-label="View name" maxlength="64" placeholder="Weekly review" required />
      <button class="sk-button">Save view</button>
      <button v-if="!sharing" type="button" class="sk-button" @click="showLink">Show link</button>
    </form>
    <label v-if="share && !sharing">Copy this link <input aria-label="View link" :value="share" readonly @focus="($event.target as HTMLInputElement).select()" />
      <span v-if="share.startsWith('#')">Append this fragment to the same report file.</span>
    </label>
    <p v-if="!sharing" role="status">{{ notice }}</p>
    <div v-for="(v, i) in views" :key="v.title">
      <a :href="hrefTo(v.route)">{{ v.title }}</a>
      <button type="button" class="sk-button" :aria-label="'Remove ' + v.title" @click="update(views.filter((_, j) => j !== i), 'View removed.')">Remove</button>
    </div>
  </component>
</template>

<style scoped>
.saved { font-size:14px; margin-bottom:10px; overflow-wrap:anywhere }
summary { cursor:pointer; padding:5px 0; font-weight:600 }
form, .saved div { display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin:8px 0 }
textarea { display:block; resize:vertical; font:inherit; line-height:1.5; margin-bottom:.8rem; }
.saved p, .saved h3 { margin-block:1rem }
input,textarea { width: min(100%, 23rem); padding:8px; border-radius:6px; border:1px solid var(--muted); color:inherit; background:transparent }
@media print { .saved { display:none } }
</style>
