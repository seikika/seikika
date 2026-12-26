<script lang="ts">
import { reactive } from "vue";

const blank = { title: "", body: "", link: "", until: "" };
/** An unsent draft outlives the page, so that looking something up does not lose it. */
const form = reactive({ ...blank });
</script>

<script setup lang="ts">
import { ref } from "vue";
import type { ApiResult } from "../api";
import { holdFocus } from "../focus";
import { usePortalApi } from "../requests";

const emit = defineEmits<{ sent: [] }>();
const api = usePortalApi();
const problem = ref("");
const busy = ref(false);

async function announce() {
  if (form.until && !(new Date(form.until).getTime() > Date.now())) {
    problem.value = "Choose a time under Show until that is still to come.";
    return;
  }
  const giveBack = holdFocus();
  busy.value = true;
  problem.value = "";
  const response = await api("/v1/announcements", { method: "POST", body: JSON.stringify({
    title: form.title,
    body: form.body,
    ...(form.link ? { link: form.link } : {}),
    // The field holds the writer's local time.
    ...(form.until ? { until: new Date(form.until).toISOString() } : {}),
  }) }).catch((): ApiResult => ({ status: 0, body: null, snapshot: null }));
  busy.value = false;
  if (response.status === 201) {
    Object.assign(form, blank);
    emit("sent");
  } else problem.value = response.body?.detail ?? "The announcement was not sent. Try again.";
  void giveBack();
}
</script>

<template>
  <form class="portal-announce" @submit.prevent="announce">
    <p class="sub">Everyone who can sign in sees it on each page until they dismiss it. It then stays under All.</p>
    <p v-if="problem" class="portal-failure" role="alert">{{ problem }}</p>
    <label>Title <input v-model="form.title" required maxlength="200" /></label>
    <label>Text <textarea v-model="form.body" rows="4" maxlength="2000" /></label>
    <label>Link <input v-model="form.link" type="url" placeholder="https://" /></label>
    <label>Show until <input v-model="form.until" type="datetime-local" /></label>
    <button type="submit" :disabled="busy || !form.title.trim()">{{ busy ? "Announcing…" : "Announce" }}</button>
  </form>
</template>

<style scoped>
.portal-announce { display: grid; gap: 12px; justify-items: start; }
.portal-announce p { margin: 0; }
.portal-announce label { display: grid; gap: 4px; inline-size: min(100%, 36rem); }
.portal-announce :is(input, textarea) { box-sizing: border-box; inline-size: 100%; min-height: 36px; padding: 6px 8px; font: inherit; }
.portal-announce button { min-height: 36px; padding-inline: 12px; font: inherit; }
</style>
