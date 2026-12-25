<script setup lang="ts">
/**
 * Find an item directly by name without first knowing its type.
 * @pageId search
 * @audience contributor
 * @task find-record
 * @alternative catalog - The catalog lets readers explore by type.
 */
/**
 * Identify ingestion and service problems in the running portal.
 * @pageId operations
 * @audience operator
 * @task diagnose-portal
 * @alternative overview - The overview summarizes software quality.
 */
import { computed } from "vue";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import type { DataGridColumn } from "@seikika/ui/data-grid";
import { useGridView } from "@seikika/ui/grid-view";
import PageHeader from "@seikika/ui/components/PageHeader.vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import type { ReportData } from "@seikika/astro-report/types";
import { ROLE, roleForEntity, type StandardRole } from "@seikika/ui/standard-role";
import type { Json, PortalApi } from "../api";
import { PortalRequestError, usePortalApi, usePortalRequest } from "../requests";
import PortalDocSearch from "./PortalDocSearch.vue";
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
const searchKey = computed(() => "seikika.grid.search:" + location.pathname + ":" + (props.projected?.portal ?? props.guestReport?.portal ?? ""));
const { grouping: searchGrouping, columnOrder: searchOrder, columnVisibility: searchVisibility, pinned: searchPinned, reset: resetSearch } = useGridView(() => searchKey.value, () => ({
  grouping: [], columnOrder: [], columnVisibility: {}, pinned: ["entity"],
}));

interface SearchRow {
  id: string;
  label: string;
  href: string;
  context?: string;
  role: StandardRole | null;
  title: string;
  titleValue: unknown;
  source: string;
  owner: string;
  ownerValue: unknown;
  ownerContext?: string;
}
function fieldText(value: unknown) {
  const mark = value as { redacted?: boolean; visible_to?: string; reason?: string } | null;
  if (mark && typeof mark === "object" && mark.redacted) {
    return mark.visible_to ? "Visible to " + mark.visible_to : mark.reason ?? "Permission required";
  }
  return typeof value === "string" || typeof value === "number" ? String(value) : "";
}
const showSource = computed(() => Boolean(props.projected?.sources));
const searchHint = computed(() => {
  const groups = [guest.value ? "" : "owner", showSource.value ? "publisher" : ""].filter(Boolean);
  if (!groups.length) return "This browser keeps that layout.";
  const named = groups.length === 1 ? groups[0] : groups.join(" or ");
  const beside = guest.value ? "" : "The owner is beside the entity. ";
  return beside + "Group by " + named + "; this browser keeps that layout.";
});
const catalog = computed(() => props.projected ?? props.guestReport);
const searchRows = computed<SearchRow[]>(() => items.value.map((entity: { id: string; label?: string; fields?: Record<string, unknown> }) => {
  const fields = entity.fields ?? {};
  const ownership = fields.ownership as { owner?: unknown; status?: unknown } | undefined;
  const ownerValue = ownership?.owner ?? fields.owner;
  const titleValue = fields.title ?? fields.displayName;
  const label = entity.label ?? entity.id;
  const role = catalog.value ? roleForEntity(catalog.value, entity.id) : null;
  const idContext = label === entity.id ? "" : entity.id;
  return {
    id: entity.id,
    label,
    href: entityLink(entity.id),
    role,
    context: [idContext, role ? ROLE[role].label : ""].filter(Boolean).join(" · ") || undefined,
    title: fieldText(titleValue),
    titleValue,
    source: props.projected?.sources?.[props.projected.entitySources?.[entity.id]?.source ?? "local"]?.title ?? props.projected?.portal ?? "",
    owner: fieldText(ownerValue),
    ownerValue,
    ownerContext: typeof ownership?.status === "string" ? ownership.status : undefined,
  };
}));
const mixedRoles = computed(() => searchRows.value.some(row => row.role === "standard") && searchRows.value.some(row => row.role === "meta"));
const searchColumns = computed<DataGridColumn<SearchRow>[]>(() => {
  const columns: DataGridColumn<SearchRow>[] = [
    { id: "entity", header: "Entity", group: "Match", size: 170, groupable: false, value: row => row.label, href: row => row.href, context: row => row.context },
  ];
  if (!guest.value) columns.push({
    id: "owner", header: "Owner", group: "Match", size: 160, value: row => row.owner, catalog: row => row.ownerValue, catalogHref: entityLink, context: row => row.ownerContext,
  });
  columns.push({ id: "title", header: "Title", group: "Detail", size: 160, groupable: false, value: row => row.title, catalog: row => row.titleValue });
  if (showSource.value) columns.push({ id: "source", header: "Publisher", group: "Detail", size: 160, value: row => row.source });
  return columns;
});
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
      <p v-else class="sub" role="status">{{ items.length }} {{ items.length === 1 ? "result" : "results" }}{{ items.length === 50 ? ". There may be more matches, so refine your search" : "" }}. {{ searchHint }}</p>
      <p v-if="mixedRoles" class="sub">A result marked Meta-standard scores a standard. Gold there means well-formed, not that the work passed. A result marked Standard scores the work.</p>
      <button v-if="items.length" type="button" class="portal-reset" @click="resetSearch">Reset columns</button>
      <div v-if="items.length" role="region" aria-label="Search results">
        <DataGrid :columns="searchColumns" :rows="searchRows" :row-key="row => row.id"
          :caption="items.length + (items.length === 1 ? ' search result' : ' search results')" leaf-noun="results"
          v-model:grouping="searchGrouping" v-model:column-order="searchOrder"
          v-model:column-visibility="searchVisibility" v-model:pinned="searchPinned" />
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
      <SectionCard v-if="body.notifications?.length" title="Notifications outside the portal" heading="h3">
        <ul>
          <li v-for="line in body.notifications" :key="line.channel">
            <strong>{{ line.channel }}</strong> ·
            <template v-if="line.off">Off: {{ line.problem }}.</template>
            <template v-else>
              In the last day: {{ line.sent }} sent, {{ line.waiting }} waiting, {{ line.skipped }} not needed, {{ line.failed }} failed<template v-if="line.unknown">, {{ line.unknown }} with an unknown result</template>.
              <template v-if="line.problem">Last problem: {{ line.problem }}.</template>
            </template>
          </li>
        </ul>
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
    <PortalDocSearch v-if="search && projected && !guest" :query="query" :within="visible" />
  </div>
</template>
