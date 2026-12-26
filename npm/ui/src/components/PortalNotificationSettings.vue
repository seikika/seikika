<script setup lang="ts">
import { ref, watch } from "vue";
import type { ApiResult } from "../api";
import { holdFocus } from "../focus";
import { usePortalApi, usePortalRequest } from "../requests";
import PortalStatus from "./PortalStatus.vue";

interface Settings {
  muted: string[];
  /** Absent where the portal sends no email. */
  email?: boolean;
}

const emit = defineEmits<{ changed: [] }>();
const api = usePortalApi();
const route = "/v1/notifications/settings";
const { result, reload } = usePortalRequest(() => route);
const settings = ref<Settings | null>(null);
const problem = ref("");
const busy = ref(false);
const muted = ref<HTMLElement>();

watch(result, (response) => { if (response?.status === 200) settings.value = response.body; });

async function change(body: { unmute?: string[]; email?: boolean }) {
  const giveBack = holdFocus();
  busy.value = true;
  problem.value = "";
  const response = await api(route, { method: "POST", body: JSON.stringify(body) })
    .catch((): ApiResult => ({ status: 0, body: null, snapshot: null }));
  busy.value = false;
  if (response.status === 200) {
    settings.value = response.body;
    emit("changed");
  } else {
    // The box shows what is saved, not what was tried.
    settings.value = settings.value && { ...settings.value };
    problem.value = response.body?.detail ?? "Your change was not saved. Try again.";
  }
  void giveBack(() => muted.value);
}
function setEmail(event: Event) {
  const box = event.target as HTMLInputElement;
  const email = box.checked;
  void change({ email }).then(() => { box.checked = settings.value?.email ?? false; });
}
</script>

<template>
  <p v-if="problem" class="portal-failure" role="alert">{{ problem }}</p>
  <PortalStatus v-if="!settings" :result="result" loading="Loading your settings…" @retry="reload" />
  <div v-else class="portal-inbox-settings">
    <template v-if="settings.email !== undefined">
      <h3>Email</h3>
      <label><input type="checkbox" :checked="settings.email" :disabled="busy" @change="setEmail" /> Email me notifications</label>
      <p class="sub">An email has the title and a link. You read the rest here. Less important notifications may not be emailed.</p>
    </template>
    <h3 ref="muted" tabindex="-1">Muted senders</h3>
    <ul v-if="settings.muted.length">
      <li v-for="name in settings.muted" :key="name">{{ name }}
        <button type="button" :disabled="busy" @click="change({ unmute: [name] })">Unmute {{ name }}</button></li>
    </ul>
    <p v-else>You have not muted anyone. To mute a sender, use the button beside one of its notifications.</p>
    <p class="sub">You find what a muted sender sent under All. It is not counted as unread and is not emailed.</p>
  </div>
</template>

<style scoped>
.portal-inbox-settings h3 { margin: 16px 0 8px; font-size: 1rem; color: inherit; letter-spacing: normal; text-transform: none; }
.portal-inbox-settings label { display: inline-flex; align-items: center; gap: 8px; min-block-size: 36px; }
.portal-inbox-settings ul { list-style: none; margin: 0; padding: 0; }
.portal-inbox-settings li { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 16px; max-width: none; padding-block: 4px; }
.portal-inbox-settings button { min-height: 36px; padding-inline: 12px; font: inherit; }
</style>
