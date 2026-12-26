<script setup lang="ts">
import { computed, ref } from "vue";
import { safeWebHref } from "@seikika/ui/entity";
import { holdFocus } from "../focus";
import { usePortalApi } from "../requests";

/** The newest announcement that the reader has not read. */
export interface Banner { id: string; revision: number; title: string; body?: string; link?: string }

const props = defineProps<{ banner: Banner }>();
const emit = defineEmits<{ dismissed: [giveBack: ReturnType<typeof holdFocus>] }>();
const api = usePortalApi();
const busy = ref(false);
const link = computed(() => {
  const href = safeWebHref(props.banner.link);
  return href === undefined ? undefined : { href, host: new URL(href).host };
});

async function dismiss() {
  const giveBack = holdFocus();
  busy.value = true;
  const { id, revision } = props.banner;
  await api("/v1/notifications/read", { method: "POST", body: JSON.stringify({ notifications: [{ id, revision }] }) }).catch(() => null);
  busy.value = false;
  emit("dismissed", giveBack);
}
</script>

<template>
  <aside class="portal-banner" aria-label="Announcement">
    <div>
      <strong>{{ banner.title }}</strong>
      <p v-if="banner.body">{{ banner.body }}</p>
      <a v-if="link" :href="link.href" target="_blank" rel="noopener noreferrer">Open on {{ link.host }}</a>
    </div>
    <button type="button" :disabled="busy" @click="dismiss">Dismiss</button>
  </aside>
</template>

<style scoped>
.portal-banner {
  display: flex; flex-wrap: wrap; align-items: start; justify-content: space-between; gap: 8px 16px; overflow-wrap: anywhere;
  margin-block: 8px; padding: 12px; background: var(--card); border: 1px solid var(--line); border-inline-start: 3px solid var(--accent); border-radius: 6px;
}
.portal-banner > div { flex: 1 1 18rem; min-width: 0; }
.portal-banner p { margin-block: 4px; white-space: pre-line; }
.portal-banner button { min-height: 36px; padding-inline: 12px; font: inherit; }
</style>
