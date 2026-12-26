<script setup lang="ts">
/**
 * Find an item directly by name without first knowing its type.
 * @pageId search
 * @entry
 * @audience contributor
 * @task find-record
 * @alternative catalog - The catalog lets readers explore by type.
 */
/**
 * Identify ingestion and service problems in the running portal.
 * @pageId operations
 * @entry
 * @audience operator
 * @task diagnose-portal
 * @alternative overview - The overview summarizes software quality.
 */
import { computed, watch } from "vue";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import type { DataGridColumn } from "@seikika/ui/data-grid";
import { useGridView } from "@seikika/ui/grid-view";
import PageHeader from "@seikika/ui/components/PageHeader.vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import type { ReportData } from "@seikika/astro-report/types";
import { ROLE, roleForEntity, type StandardRole } from "@seikika/ui/standard-role";
import type { Json, PortalApi } from "../api";
import { PortalRequestError, usePortalApi, usePortalRequest } from "../requests";
import { brokenEntities, ago, browsable, fieldsOf, findEntities, kindTitle, rank, titleOf } from "../catalog";
import PortalDocSearch from "./PortalDocSearch.vue";
import PortalStatus from "./PortalStatus.vue";

const props = defineProps<{ mode: string; query: string; guestReport?: ReportData; publicCatalog?: boolean; projected?: ReportData; scoped?: boolean; reading?: number; /** The catalog itself is still on its way. */ pending?: boolean }>();
const search = computed(() => props.mode === "search");
const guestSearch = computed(() => search.value ? props.guestReport : undefined);
const api = usePortalApi();
let publicList = false;
const readView: PortalApi = async (path, init) => {
  if (path.startsWith("/v1/entities?") && !props.publicCatalog && !publicList) {
    const projected = await api(path + "&fields=title,displayName,name,description,ownership,owner", init);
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
// What this page says about the portal follows the catalog on screen.
watch(() => props.projected?.snapshot, (now, before) => { if (before != null && now !== before) reload(); });
const body = computed(() => result.value?.body);
const guest = computed(() => Boolean(guestSearch.value) || body.value?.viewer?.method === "guest");
const items = computed(() => {
  const data = guestSearch.value;
  if (!data) {
    const answered = body.value?.items ?? [];
    const shown = props.projected;
    if (!shown || !props.query.trim()) return answered;
    // The server answers in id order and stops at fifty, which can leave the best match out. The catalog on screen has them all.
    const best = findEntities(shown, props.query, 50, visible.value).map(({ id, kind }) => ({ id, kind, fields: fieldsOf(shown, id) }));
    const held = new Set(best.map(({ id }) => id));
    return [...best, ...answered.filter(({ id }: { id: string }) => !held.has(id))].slice(0, 50);
  }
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
interface Failure { failures: number; status: string; at: string; retry_after?: string | null; error?: { message?: string } | null }
interface Source { warnings?: { message: string; at: string }[]; name: string; runtime: string; registered: string | null; last_read: Record<string, Json>; failed_reads?: Record<string, Failure> }
/** One line for each thing that went wrong with a source: its record kinds often fail for the same reason. */
function failures(source: Source) {
  const said = new Map<string, { kinds: string[]; failure: Failure }>();
  for (const [kind, failure] of Object.entries(source.failed_reads ?? {})) {
    const message = failure.error?.message ?? "";
    const held = said.get(message);
    if (held) held.kinds.push(kind);
    else said.set(message, { kinds: [kind], failure });
  }
  return [...said].map(([message, { kinds, failure }]) => ({ message, kinds, failure }));
}
/** The sources that need somebody come first. */
const connectors = computed<Source[]>(() => {
  const all: Source[] = body.value?.connectors ?? [];
  return [...all.filter(source => failures(source).length), ...all.filter(source => !failures(source).length)];
});
/** Reported ids that no source lists, by kind: one gap in a portal's setup can leave out thousands. While sources are being read, theirs may be next. */
const orphans = computed(() => {
  const kinds = new Map<string, string[]>();
  if (!props.reading) for (const id of (body.value?.orphans ?? []) as string[]) {
    const kind = id.slice(0, id.indexOf(":"));
    kinds.set(kind, [...kinds.get(kind) ?? [], id]);
  }
  return [...kinds].map(([kind, ids]) => ({ kind, ids })).sort((a, b) => a.ids.length - b.ids.length);
});
const warned = computed(() => search.value ? [] : connectors.value.filter(source => source.warnings?.length && !failures(source).length));
const failing = computed(() => search.value ? [] : connectors.value.filter(source => failures(source).length));
/** A connector's reads in one line. The oldest one says how old its data can be. */
function reads(record: Record<string, Json>) {
  const times = Object.values(record);
  const never = times.filter(time => !time).length;
  const oldest = times.filter(Boolean).map(String).sort()[0];
  return [times.length + (times.length === 1 ? " kind" : " kinds"), oldest && "oldest read " + ago(oldest), never && never + " with nothing read yet"].filter(Boolean).join(" · ");
}
/** Entities that name something the catalog lacks, which the catalog on screen shows more plainly than a dropped relation. */
const broken = computed(() => !search.value && props.projected ? brokenEntities(props.projected) : []);
const diagnostics = computed<{ code: string; location: string; message: string }[]>(() => {
  const all = body.value?.diagnostics ?? [];
  const named = broken.value.some(entity => entity.missing.some(item => item.label !== "Owner"));
  return named ? all.filter((item: { code: string }) => item.code !== "relation.dropped") : all;
});
const problemCount = computed(() => !search.value && result.value?.status === 200
  ? failing.value.length + warned.value.length + broken.value.reduce((sum, entity) => sum + entity.missing.length, 0)
    + orphans.value.length + [body.value.unverified_ownership, diagnostics.value].reduce((sum, list) => sum + (list?.length ?? 0), 0) : 0);
const searchKey = computed(() => "seikika.grid.search:" + location.pathname + ":" + (props.projected?.portal ?? props.guestReport?.portal ?? ""));
const { grouping: searchGrouping, columnOrder: searchOrder, columnVisibility: searchVisibility, pinned: searchPinned, reset: resetSearch } = useGridView(() => searchKey.value, () => ({
  grouping: [], columnOrder: [], columnVisibility: {}, pinned: ["entity"],
}));

interface SearchRow {
  id: string;
  label: string;
  kind: string;
  description: string;
  href: string;
  context?: string;
  role: StandardRole | null;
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
const known = (id: string) => Object.values(catalog.value?.catalog ?? {}).some(ids => ids.includes(id));
/** Best matches first, and the portal's own model after what people work on. */
function standing(row: SearchRow) {
  const data = catalog.value;
  const kind = data && Object.keys(data.catalog).find(name => data.catalog[name].includes(row.id));
  const term = props.query.trim().toLowerCase();
  const at = rank(term, row.label, row.id, row.description) ?? 5;
  // Whoever types a whole name wants that thing, whatever it is.
  return row.label.toLowerCase() === term ? 0 : at + 1 + (data && kind && !browsable(data, kind) ? 10 : 0);
}
const searchRows = computed<SearchRow[]>(() => items.value.map((entity: { id: string; kind?: string; label?: string; fields?: Record<string, unknown> }) => {
  const fields = entity.fields ?? {};
  const ownership = fields.ownership as { owner?: unknown; status?: unknown } | undefined;
  const ownerValue = ownership?.owner ?? fields.owner ?? catalog.value?.views?.[entity.id]?.owner?.owner;
  const kind = catalog.value ? Object.entries(catalog.value.catalog).find(([, ids]) => ids.includes(entity.id))?.[0] : entity.kind;
  const label = [fields.title, fields.displayName, fields.name].map(fieldText).find(Boolean) || (entity.label !== entity.id && entity.label) || (catalog.value ? titleOf(catalog.value, entity.id) : entity.id);
  // An id is a last resort. Its kind has a column of its own.
  const name = label === entity.id && kind ? label.slice(label.indexOf(":") + 1) : label;
  const role = catalog.value ? roleForEntity(catalog.value, entity.id) : null;
  const idContext = name === entity.id ? "" : entity.id;
  return {
    id: entity.id,
    label: name,
    // The results can arrive before the report that knows the kinds' titles.
    kind: kind ? kindTitle(catalog.value, kind) : "",
    description: fieldText(fields.description),
    href: entityLink(entity.id),
    role,
    context: [idContext, role ? ROLE[role].label : ""].filter(Boolean).join(" · ") || undefined,
    source: props.projected?.sources?.[props.projected.entitySources?.[entity.id]?.source ?? "local"]?.title ?? props.projected?.portal ?? "",
    owner: typeof ownerValue === "string" && catalog.value ? titleOf(catalog.value, ownerValue) : fieldText(ownerValue),
    ownerValue,
    ownerContext: typeof ownership?.status === "string" ? ownership.status : undefined,
  };
})
  .map((row: SearchRow) => ({ row, at: standing(row) })).sort((a: { at: number }, b: { at: number }) => a.at - b.at).map(({ row }: { row: SearchRow }) => row));
const mixedRoles = computed(() => searchRows.value.some(row => row.role === "standard") && searchRows.value.some(row => row.role === "meta"));
const searchColumns = computed<DataGridColumn<SearchRow>[]>(() => {
  const columns: DataGridColumn<SearchRow>[] = [
    { id: "entity", header: "Name", group: "Match", size: 260, groupable: false, value: row => row.label, href: row => row.href, context: row => row.context },
  ];
  columns.push({ id: "kind", header: "Kind", group: "Match", size: 130, value: row => row.kind });
  if (!guest.value) columns.push({
    id: "owner", header: "Owner", group: "Match", size: 160, value: row => row.owner, href: row => typeof row.ownerValue === "string" && known(row.ownerValue) ? entityLink(row.ownerValue) : undefined, context: row => row.ownerContext,
  });
  columns.push({ id: "description", header: "Description", group: "Match", size: 340, groupable: false, value: row => row.description });
  if (showSource.value) columns.push({ id: "source", header: "Publisher", group: "Detail", size: 160, value: row => row.source });
  return columns;
});
</script>

<template>
  <div class="view">
    <PageHeader heading="h2" :title="search ? (query ? 'Search · ' + query : 'Search') : 'Operations'">
      <template v-if="result?.status === 200 && !search" #meta>
        <p class="sub">Catalog version <code>{{ body.snapshot }}</code>, worked out in {{ body.recompute_ms }} ms</p>
      </template>
    </PageHeader>
    <PortalStatus v-if="!guestSearch && (result?.status !== 200 || (search && pending))" :result="result?.status === 200 ? null : result"
      :loading="search ? 'Searching entities…' : 'Loading operations…'" @retry="reload" />
    <SectionCard v-else-if="search" title="Results" heading="h3">
      <p v-if="!items.length && reading" class="sub" role="status">Nothing that has been read so far matches{{ query ? ` “${query}”` : "" }}.</p>
      <p v-else-if="!items.length" class="sub" role="status">No entities match{{ query ? ` “${query}”` : "" }}. Try another search term.</p>
      <p v-else class="sub" role="status">{{ items.length }} {{ items.length === 1 ? "result" : "results" }}{{ items.length === 50 ? ". There may be more matches, so refine your search" : "" }}.<template v-if="showSource"> {{ searchHint }}</template></p>
      <p v-if="mixedRoles" class="sub">A result marked Meta-standard scores a standard. Gold there means well-formed, not that the work passed. A result marked Standard scores the work.</p>
      <button v-if="items.length && showSource" type="button" class="portal-reset" @click="resetSearch">Reset columns</button>
      <div v-if="items.length" role="region" aria-label="Search results">
        <table v-if="!showSource" class="portal-list">
          <thead><tr><th scope="col">Name</th><th scope="col">Kind</th><th v-if="!guest" scope="col">Owner</th></tr></thead>
          <tbody>
            <tr v-for="row in searchRows" :key="row.id">
              <td><a :href="row.href">{{ row.label }}</a><span v-if="row.description" class="sub">{{ row.description }}</span><code v-if="row.label !== row.id" class="sub">{{ row.id }}</code></td>
              <td data-label="Kind">{{ row.kind }}<span v-if="row.role" class="sub">{{ ROLE[row.role].label }}</span></td>
              <td v-if="!guest" data-label="Owner" :data-empty="row.owner ? undefined : ''">
                <a v-if="typeof row.ownerValue === 'string' && known(row.ownerValue)" :href="entityLink(row.ownerValue)">{{ row.owner }}</a><template v-else>{{ row.owner }}</template>
                <span v-if="row.ownerContext" class="sub">{{ row.ownerContext }}</span>
              </td>
            </tr>
          </tbody>
        </table>
        <DataGrid v-else :columns="searchColumns" :rows="searchRows" :row-key="row => row.id"
          :caption="items.length + (items.length === 1 ? ' search result' : ' search results')" leaf-noun="results"
          v-model:grouping="searchGrouping" v-model:column-order="searchOrder"
          v-model:column-visibility="searchVisibility" v-model:pinned="searchPinned" />
      </div>
    </SectionCard>
    <template v-else>
      <p><strong>{{ problemCount ? problemCount + (problemCount === 1 ? " problem" : " problems") + " found" : "No problems found" }}</strong></p>
      <SectionCard v-if="problemCount" title="Problems" heading="h3">
        <p v-if="failing.length" class="sub">Correct a source that could not be read where the portal runs. The portal keeps trying, and <code>seikika doctor</code> checks every connector at once.</p>
        <p v-if="orphans.length" class="sub">Things that no source lists have no page. Add them to a source, or let the source that reports them list them too, under <code>identityFrom</code> of their kind.</p>
        <ul class="ops-list">
          <li v-for="source in failing" :key="'source ' + source.name"><strong>{{ source.name }}</strong> could not be read.
            <div v-for="item in failures(source)" :key="item.message"><code v-if="item.message">{{ item.message }}</code><span class="sub">Affects {{ item.kinds.join(", ") }}. Tried {{ ago(item.failure.at) }}{{ item.failure.failures > 1 ? ", " + item.failure.failures + " times in a row" : "" }}.</span></div></li>
          <template v-for="entity in broken" :key="'broken ' + entity.id"><li v-for="item in entity.missing" :key="item.label + item.id"><a :href="entityLink(entity.id)">{{ entity.title }}</a> names what is not in the catalog:
            {{ item.label.toLowerCase() }} <code>{{ item.id }}</code>. Correct its source file, or add what is missing.</li></template>
          <li v-for="id in body.unverified_ownership" :key="id"><a :href="entityLink(id)">{{ projected ? titleOf(projected, id) : id }}</a> has an owner that nobody has confirmed. Its page says what is missing.</li>
          <li v-for="{ kind, ids } in orphans" :key="'unlisted ' + kind"><template v-if="ids.length === 1">Something reports facts about <code>{{ ids[0] }}</code>, but no source lists it.</template><template v-else>Something reports facts about {{ ids.length.toLocaleString() }} things of the kind <code>{{ kind }}</code> that no source lists. The first is <code>{{ ids[0] }}</code>.</template></li>
          <li v-for="source in warned" :key="'warned ' + source.name"><strong>{{ source.name }}</strong> gave a warning, so something of it may be missing.
            <div v-for="item in source.warnings" :key="item.message"><code>{{ item.message }}</code><span class="sub">Said {{ ago(item.at) }}.</span></div></li>
          <li v-for="(diagnostic, index) in diagnostics" :key="index">{{ diagnostic.message }} <span class="sub">In <code>{{ diagnostic.location }}</code> · <code>{{ diagnostic.code }}</code></span></li>
        </ul>
      </SectionCard>
      <SectionCard title="Connectors" heading="h3">
        <p v-if="!body.connectors.length" class="sub">No connectors are registered.</p>
        <template v-else>
        <table class="portal-list" aria-label="Connectors">
          <thead><tr><th>Connector</th><th>Last full read</th><th>Runs</th><th>Registered</th></tr></thead>
          <tbody>
            <tr v-for="connector in connectors" :key="connector.name">
              <td><strong>{{ connector.name }}</strong> <span v-if="failures(connector).length" class="sk-badge" data-tone="danger">Could not be read</span><span v-else-if="connector.warnings?.length" class="sk-badge" data-tone="warning">Warning</span></td>
              <td data-label="Last full read"><span v-if="!entries(connector.last_read).length" class="sub">No reads recorded</span><details v-else><summary>{{ reads(connector.last_read) }}</summary><div v-for="[kind, time] in entries(connector.last_read)" :key="kind">{{ kind }} · <time v-if="time" :datetime="String(time)" :title="String(time)">{{ ago(String(time)) }}</time><template v-else>never</template></div></details></td>
              <td data-label="Runs">{{ connector.runtime === "in-image" ? "with the portal" : connector.runtime === "remote" ? "on its own" : connector.runtime }}</td><td data-label="Registered">{{ connector.registered ? ago(connector.registered) : 'Not registered' }}</td>
            </tr>
          </tbody>
        </table>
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
    </template>
    <PortalDocSearch v-if="search && projected && !guest" :query="query" :within="visible" />
  </div>
</template>
