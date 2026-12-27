<script setup lang="ts">
/** Records that a source no longer reports, and the choice to let them go. */
import { ref } from "vue";
import type { ApiResult } from "../api";
import { ago } from "../catalog";
import { usePortalApi } from "../requests";

const props = defineProps<{ source: string; kind: string; removal: { missing: number; existing: number; reason: string; at: string } }>();
const emit = defineEmits<{ accepted: [] }>();
const api = usePortalApi();
const busy = ref(false);
const problem = ref("");
const said = ref("");

/** The portal reads the source once more, so the answer comes after that read. */
async function accept() {
  busy.value = true;
  problem.value = "";
  const failed = (): ApiResult => ({ status: 0, body: null, snapshot: null });
  const asked = await api("/v1/connectors/" + encodeURIComponent(props.source) + "/resync", {
    method: "POST", body: JSON.stringify({ kind: props.kind, accept_removals: props.removal.missing }),
  }).catch(failed);
  if (asked.status !== 202) {
    problem.value = asked.body?.detail ?? "The portal did not take the request. Try again.";
    busy.value = false;
    return;
  }
  said.value = "Reading " + props.source + " again before anything is removed.";
  const read = await api("/v1/commands/" + encodeURIComponent(asked.body.command) + "?wait=30").catch(failed);
  busy.value = false;
  said.value = read.body?.status === "succeeded" ? "" : "The read has not finished. Load this page again to see what came of it.";
  emit("accepted");
}
const count = (n: number) => n.toLocaleString();
</script>

<template>
  <strong>{{ source }}</strong> no longer reports {{ count(removal.missing) }} of {{ count(removal.existing) }} <code>{{ kind }}</code> records. The catalog still shows them.
  <span class="sub">Found {{ ago(removal.at) }}. They stay because {{ removal.reason }}. A source that loses nearly everything at once is often broken, so check it first.</span>
  <p v-if="problem" class="portal-failure" role="alert">{{ problem }}</p>
  <p v-if="said" class="sub" role="status">{{ said }}</p>
  <p><button type="button" :disabled="busy" @click="accept">{{ busy ? "Reading again…" : removal.missing === 1 ? "Remove it" : "Remove these " + count(removal.missing) }}</button></p>
</template>
