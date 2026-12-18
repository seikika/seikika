<script setup lang="ts">
import EditionLabel from "./EditionLabel.vue";
import { findingLink, useIdentity } from "../lib/snapshot-identity";
import { computed, ref, watch } from "vue";
import { currentRoute, hrefTo, routingMode } from "../lib/nav";
import { savedViews, type SavedView } from "../lib/portfolio";
import type { Destination } from "../lib/share-view";

const props = defineProps<{ storage: string; destination?: Destination }>();
// Path hosting uses the base directory for the overview. A query by itself
// needs its page name before savedViews can validate it as a report route.
const path = props.destination?.route ?? currentRoute().slice(1);
const original = !path || path.startsWith("?") ? "overview" + path : path;
const digest = useIdentity();
const finding = computed(() => findingLink(original,digest.value));
const route = computed(() => finding.value?.route ?? original);
const address = ref<HTMLTextAreaElement>();
const views = ref<SavedView[]>([]);
const title = ref("");
const notice = ref("");
const href = computed(() => hrefTo(route.value));
const base = routingMode() === "hash" ? location.origin + location.pathname : location.origin;
const share = computed(() => location.protocol === "file:" ? href.value : new URL(href.value, base).href);
watch(() => props.storage, key => {
  views.value = [];
  notice.value = title.value = "";
  try { views.value = savedViews(localStorage.getItem(key)); }
  catch { notice.value = "Device storage unavailable. Keep this tab open or copy the link."; }
}, { immediate: true });
function update(next: SavedView[], message: string) {
  views.value = next;
  try {
    localStorage.setItem(props.storage, JSON.stringify(next));
    notice.value = message;
  } catch { notice.value = "Changed only in this tab. Device storage unavailable."; }
}
function save() {
  if (finding.value?.state === "pending") return;
  const entry = { title: title.value.trim(), route:route.value };
  if (!savedViews(JSON.stringify([entry])).length) {
    notice.value = "Give this report view a name. Action pages cannot be saved.";
    return;
  }
  if (views.value.length >= 24) { notice.value = "Remove a view before adding another."; return; }
  if (views.value.some(v => v.title === entry.title)) { notice.value = "That name is already taken."; return; }
  update([entry, ...views.value], "Saved on this device.");
  title.value = "";
}
async function copyLink() {
  try {
    await navigator.clipboard.writeText(share.value);
    notice.value = "Link copied.";
  } catch {
    address.value?.focus();
    address.value?.select();
    notice.value = "Copy the selected address using your device’s copy command.";
  }
}
</script>

<template>
  <div class="saved">
    <p v-if="destination"><strong>{{ destination.label }}</strong></p>
    <template v-if="finding">
      <EditionLabel />
      <p v-if="finding.state === 'pending'" role="status">Checking the data ID…</p>
      <p v-else-if="finding.state === 'different' || finding.state === 'unavailable'">This link still points to the original data. The open report could not confirm the match.</p>
      <p v-else-if="finding.state === 'match'">This finding opens only with matching report data. Keep the original report file in case this address changes.</p>
      <p v-else>The link reopens a selection. Its evidence may change when the report is replaced.</p>
    </template>
    <textarea v-if="finding?.state !== 'pending'" ref="address" aria-label="View link" :value="share" readonly rows="3" @focus="address?.select()" />
    <p v-if="share.startsWith('#')">Append this fragment to the same report file.</p>
    <button type="button" class="sk-button" :disabled="finding?.state === 'pending'" @click="copyLink">Copy link</button>
    <p role="status">{{ notice }}</p>
    <p>Only filters in the address reopen. Expanded rows reset.</p>
    <h3>Saved on this device ({{ views.length }})</h3>
    <form @submit.prevent="save">
      <input v-model="title" aria-label="View name" maxlength="64" placeholder="Weekly review" required />
      <button class="sk-button" :disabled="finding?.state === 'pending'">Save view</button>
    </form>
    <div v-for="(v, i) in views" :key="v.title">
      <a :href="hrefTo(v.route)">{{ v.title }}</a>
      <button type="button" class="sk-button" :aria-label="'Remove ' + v.title" @click="update(views.filter((_, j) => j !== i), 'View removed.')">Remove</button>
    </div>
  </div>
</template>

<style scoped>
.saved { font-size:14px; margin-bottom:10px; overflow-wrap:anywhere }
form, .saved div { display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin:8px 0 }
textarea { display:block; resize:vertical; font:inherit; line-height:1.5; margin-bottom:.8rem; }
.saved p, .saved h3 { margin-block:1rem }
input,textarea { width: min(100%, 23rem); padding:8px; border-radius:6px; border:1px solid var(--muted); color:inherit; background:transparent }
@media print { .saved { display:none } }
</style>
