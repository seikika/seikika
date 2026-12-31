<script setup lang="ts">
import { computed, ref, watch } from "vue";
import Badge from "@seikika/ui/components/Badge.vue";
import DataValue from "@seikika/ui/components/DataValue.vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { holdFocus } from "../focus";
import { usePortalRequest } from "../requests";
import { plain, time, withheld, type Listed, type Panel } from "../panels";

const props = defineProps<{ id: string; panel: Listed; snapshot?: string | number | null; refreshes: number }>();
const SHOWN = 3;
const all = ref(false);
// A live panel answers from the last minute unless the reader asked the tools again.
const fresh = ref(false);
const { result, loading, reload } = usePortalRequest(() =>
  "/v1/entities/" + encodeURIComponent(props.id) + "/panels/" + encodeURIComponent(props.panel.name) + (fresh.value ? "?fresh=true" : ""));
const button = ref<HTMLElement>();
let giveBack: ReturnType<typeof holdFocus> | undefined;
watch(loading, (busy) => { if (!busy) { void giveBack?.(() => button.value); giveBack = undefined; } });
function readAgain() {
  giveBack = holdFocus();
  again();
}
function again() {
  if (props.panel.live && !fresh.value) fresh.value = true;
  else reload();
}
watch(() => props.refreshes, again);
watch(() => props.snapshot, () => { if (!props.panel.live) reload(); });

const body = computed(() => result.value?.status === 200 ? result.value.body as Panel : null);
const items = computed(() => body.value && !withheld(body.value.items) ? body.value.items : []);
const redacted = computed(() => body.value && withheld(body.value.items) ? body.value.items : null);
const refusal = computed(() => result.value && result.value.status !== 200
  ? (result.value.body as { detail?: string } | null)?.detail ?? "It could not be read" : null);
const problems = computed(() => (body.value?.sources ?? []).filter(s => s.state !== "read"));
const readAt = computed(() => (body.value?.sources ?? []).map(s => s.read_at).filter(at => at != null).sort()[0]);
const stale = computed(() => (body.value?.sources ?? []).some(s => s.stale));
const several = computed(() => props.panel.team || new Set(items.value.map(i => i.key)).size > 1);
const empty = computed(() => body.value && !redacted.value && !items.value.length && !problems.value.length && !body.value.problem);
</script>

<template>
  <SectionCard :title="panel.title" heading="h3" class="portal-panel" :aria-busy="loading">
    <p v-if="!result" class="sub" role="status">Reading…</p>
    <p v-else-if="refusal" role="status">{{ refusal }}.</p>
    <template v-else-if="body">
      <p v-if="redacted" class="sub"><DataValue :value="redacted" /></p>
      <p v-if="body.problem" class="sub">{{ body.problem }}.</p>
      <p v-for="s in problems" :key="s.connector + s.key" role="status">{{ s.state === "unknown" ? "The tool has nothing by this name, does not show it to the portal, or is at another address" : s.problem ?? "Its connector has not read it yet" }}<template v-if="s.key && s.state === 'unknown'">{{ ": " }}<code>{{ s.key }}</code></template></p>
      <p v-if="empty" class="sub">{{ body.empty ?? "Nothing to show" }}.</p>
      <ul v-if="items.length">
        <li v-for="(item, i) in all ? items : items.slice(0, SHOWN)" :key="i">
          <Badge v-if="item.status" :tone="item.tone">{{ item.status }}</Badge>
          <a v-if="item.url" :href="item.url" rel="noopener noreferrer">{{ item.title }}</a><strong v-else>{{ item.title }}</strong>
          <span v-if="item.detail" class="portal-panel-detail">{{ item.detail }}</span>
          <span class="portal-panel-facts sub">
            <span v-if="several">{{ item.key }}</span>
            <span v-for="fact in item.facts" :key="fact.label">{{ fact.label }} <strong>{{ plain(fact.value) }}</strong></span>
            <time v-if="item.at" :datetime="item.at">{{ time(item.at) }}</time>
          </span>
        </li>
      </ul>
      <button v-if="!all && items.length > SHOWN" type="button" @click="all = true">Show all {{ items.length }}</button>
      <p v-if="body.total > items.length && !redacted" class="sub">{{ all || items.length <= SHOWN ? "Showing" : "The portal reads" }} the first {{ items.length }} of {{ body.total }}.</p>
    </template>
    <p class="portal-panel-foot sub">
      <a v-for="link in body?.links" :key="link.key" :href="link.url" rel="noopener noreferrer">Open {{ link.key }}</a>
      <span v-if="panel.team">Everything this team owns</span>
      <span v-if="readAt">Read <time :datetime="readAt">{{ time(readAt) }}</time><strong v-if="stale">, older than it should be</strong></span>
      <button v-if="panel.live && result" ref="button" type="button" :disabled="loading" :aria-label="(loading ? 'Reading… ' : 'Read again: ') + panel.title" @click="readAgain">{{ loading ? "Reading…" : "Read again" }}</button>
    </p>
  </SectionCard>
</template>
