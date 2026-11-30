<script setup lang="ts">
import { computed } from "vue";
import DataValue from "@seikika/ui/components/DataValue.vue";
import PageHeader from "@seikika/ui/components/PageHeader.vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import type { ReportData } from "@seikika/astro-report/types";
import type { Json, PortalApi } from "../api";
import { PortalRequestError, usePortalApi, usePortalRequest } from "../requests";
import PortalStatus from "./PortalStatus.vue";

const props = defineProps<{ mode: string; query: string; guestReport?: ReportData; publicCatalog?: boolean; projected?: ReportData; scoped?: boolean }>();
const search = computed(() => props.mode === "search");
const guestSearch = computed(() => search.value ? props.guestReport : undefined);
const api = usePortalApi();
let publicList = false;
const readView: PortalApi = async (path, init) => {
  if (path.startsWith("/v1/entities?") && !props.publicCatalog && !publicList) {
    const projected = await api(path + "&fields=title,displayName,ownership,owner", init);
    // A direct guest search may run before the host has received its audience projection.
    if (projected.status !== 400 || projected.body?.code !== "public-catalog-query" || init?.signal?.aborted) return projected;
    publicList = true;
  }
  return api(path, init);
};
const visible = computed(() => props.scoped ? new Set(Object.values(props.projected?.catalog ?? {}).flat()) : null);
const readScopedView: PortalApi = async (path, init) => {
  const ids = visible.value;
  let page = await readView(path, init);
  if (!ids || !path.startsWith("/v1/entities?")) return page;
  const rows: Json[] = [];
  const snapshot = page.snapshot;
  const cursors = new Set<string>();
  while (page.status === 200 && !init?.signal?.aborted) {
    if (page.snapshot !== snapshot) throw new PortalRequestError("Search results changed", "The catalog changed while results were loading. Retry the search for a consistent snapshot.");
    rows.push(...(page.body.items ?? []).filter((item: { id: string }) => ids.has(item.id)));
    const cursor = page.body.next_cursor;
    if (!cursor || rows.length >= 50 || rows.length === ids.size) {
      return { ...page, body: { ...page.body, items: rows.slice(0, 50) } };
    }
    if (cursors.has(cursor)) throw new PortalRequestError("Search could not finish", "The catalog returned an invalid continuation. Retry, or contact your portal operator if the problem persists.");
    cursors.add(cursor);
    page = await readView(path + "&" + new URLSearchParams({ cursor }), init);
  }
  return page;
};
const { result, reload } = usePortalRequest(() => {
  if (!search.value) return "/v1/views/ops";
  return guestSearch.value ? null : "/v1/entities?" + new URLSearchParams({ q: props.query, limit: "50" });
}, { request: readScopedView, scope: () => search.value && visible.value });
const body = computed(() => result.value?.body);
const guest = computed(() => Boolean(guestSearch.value) || body.value?.viewer?.method === "guest");
const items = computed(() => {
  const data = guestSearch.value;
  if (!data) return body.value?.items ?? [];
  const term = props.query.trim().toLowerCase();
  return Object.values(data.catalog).flat().map(id => ({
    id,
    label: data.entitySources?.[id]?.original ?? id,
    fields: data.entityOverview?.[id] ?? {},
  })).filter(({ id, label, fields }) => [id, label, fields.title, fields.displayName, fields.name]
    .some(value => typeof value === "string" && value.toLowerCase().includes(term))).slice(0, 50);
});
const entityLink = (id: string) => "#entity/" + encodeURIComponent(id);
const entries = (record: Record<string, Json> | undefined) => Object.entries(record ?? {});
</script>

<template>
  <div class="view">
    <PageHeader heading="h2" :title="search ? (query ? 'Search · ' + query : 'Search') : 'Operations'">
      <template v-if="result?.status === 200 && !search" #meta>
        <p class="sub">Snapshot <code>{{ body.snapshot }}</code> · input version {{ body.input_version }} · last recompute {{ body.recompute_ms }} ms</p>
      </template>
    </PageHeader>
    <PortalStatus v-if="!guestSearch && result?.status !== 200" :result="result"
      :loading="search ? 'Searching entities…' : 'Loading operations…'" @retry="reload" />
    <SectionCard v-else-if="search" title="Results" heading="h3">
      <p v-if="!items.length" class="sub" role="status">No entities match{{ query ? ` “${query}”` : "" }}. Try another search term.</p>
      <p v-else class="sub" role="status">{{ items.length }} {{ items.length === 1 ? "result" : "results" }}{{ items.length === 50 ? " shown; there may be more matches, so refine your search" : "" }}.</p>
      <p v-if="items.length" class="sub portal-table-hint">Scroll horizontally to see all columns.</p>
      <div v-if="items.length" class="portal-table-wrap" role="region" aria-label="Search results" tabindex="0">
      <table class="portal-table">
        <thead><tr><th>Entity</th><th v-if="projected?.sources">Source</th><th>Title</th><th v-if="!guest">Owner</th></tr></thead>
        <tbody>
          <tr v-for="entity in items" :key="entity.id">
            <td><a :href="entityLink(entity.id)">{{ entity.label ?? entity.id }}</a></td>
            <td v-if="projected?.sources">{{ projected.sources[projected.entitySources?.[entity.id]?.source ?? 'local']?.title }}</td>
            <td><DataValue :value="entity.fields.title ?? entity.fields.displayName" /></td>
            <td v-if="!guest">
              <DataValue :value="entity.fields.ownership?.owner ?? entity.fields.owner" :entity-href="entityLink" />
              <span v-if="entity.fields.ownership?.status" class="sub"> ({{ entity.fields.ownership.status }})</span>
            </td>
          </tr>
        </tbody>
      </table>
      </div>
    </SectionCard>
    <template v-else>
      <SectionCard title="Connectors" heading="h3">
        <p v-if="!body.connectors.length" class="sub">No connectors are registered.</p>
        <template v-else>
        <p class="sub portal-table-hint">Scroll horizontally to see all columns.</p>
        <div class="portal-table-wrap" role="region" aria-label="Connectors" tabindex="0">
        <table class="portal-table">
          <thead><tr><th>Connector</th><th>Runtime</th><th>Registered</th><th>Last full read</th></tr></thead>
          <tbody>
            <tr v-for="connector in body.connectors" :key="connector.name">
              <td>{{ connector.name }}</td><td>{{ connector.runtime }}</td><td>{{ connector.registered ?? 'Not registered' }}</td>
              <td><span v-if="!entries(connector.last_read).length" class="sub">No reads recorded</span><div v-for="[kind, time] in entries(connector.last_read)" :key="kind">{{ kind }} · {{ time ?? 'never' }}</div></td>
            </tr>
          </tbody>
        </table>
        </div>
        </template>
      </SectionCard>
      <SectionCard :title="'Pending commands (' + body.pending_commands.length + ')'" heading="h3">
        <ul v-if="body.pending_commands.length">
          <li v-for="command in body.pending_commands" :key="command.id">{{ command.id }} · {{ command.command }} {{ command.kind ?? command.kinds?.join(', ') }} via {{ command.connector }} ({{ command.status }})</li>
        </ul>
        <p v-else class="sub">No commands are pending.</p>
      </SectionCard>
      <SectionCard title="Diagnostics" heading="h3">
        <p v-if="!body.unverified_ownership.length && !body.orphans.length && !body.diagnostics.length" class="sub">No diagnostics to show.</p>
        <ul v-else>
          <li v-for="id in body.unverified_ownership" :key="id">Unverified ownership claim · <a :href="entityLink(id)">{{ id }}</a></li>
          <li v-for="id in body.orphans" :key="id">Orphan (no identity source) · <code>{{ id }}</code></li>
          <li v-for="(diagnostic, index) in body.diagnostics" :key="index">{{ diagnostic.code }} · {{ diagnostic.location }} — {{ diagnostic.message }}</li>
        </ul>
      </SectionCard>
    </template>
  </div>
</template>
