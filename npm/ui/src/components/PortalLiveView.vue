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
import { computed, ref, watch } from "vue";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import type { DataGridColumn } from "@seikika/ui/data-grid";
import { useGridView } from "@seikika/ui/grid-view";
import PageHeader from "@seikika/ui/components/PageHeader.vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { words } from "@seikika/ui/entity";
import type { ReportData } from "@seikika/astro-report/types";
import { ROLE, roleForEntity, type StandardRole } from "@seikika/ui/standard-role";
import type { Json, PortalApi } from "../api";
import { listed } from "../attention";
import { PortalRequestError, usePortalApi, usePortalRequest } from "../requests";
import { portalQuery } from "../graphql";
import { keptInPlace } from "@seikika/ui/place";
import { ago, allMatches, answersFor, brokenEntities, browsable, fieldsOf, kindTitle, rank, titleOf } from "../catalog";
import { explain } from "../diagnostics";
import PortalDocSearch from "./PortalDocSearch.vue";
import KeptDetails from "./KeptDetails.vue";
import PortalHeldRemoval from "./PortalHeldRemoval.vue";
import PortalStatus from "./PortalStatus.vue";

const props = defineProps<{ mode: string; query: string; guestReport?: ReportData; publicCatalog?: boolean; projected?: ReportData; scoped?: boolean; reading?: number; /** The catalog itself is still on its way. */ pending?: boolean }>();
const search = computed(() => props.mode === "search");
const guestSearch = computed(() => search.value ? props.guestReport : undefined);
const api = usePortalApi();
let publicList = false;
const readView: PortalApi = async (path, init) => {
  if (path === "/v1/views/ops") return portalQuery(api, ["PortalOperations"], init);
  if (path.startsWith("/v1/entities?") && !props.publicCatalog && !publicList) {
    const params = new URLSearchParams(path.split("?")[1]);
    const projected = await portalQuery(api, ["Search", { q: params.get("q"), cursor: params.get("cursor") }], init);
    // Direct guest searches can precede the host's audience projection.
    if (projected.status !== 401 || init?.signal?.aborted) return projected;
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
  return guestSearch.value || !props.query.trim() ? null : "/v1/entities?" + new URLSearchParams({ q: props.query, limit: "50" });
}, { request: readScopedView, scope: () => search.value && visible.value });
// What this page says about the portal follows the catalog on screen.
watch(() => props.projected?.snapshot, (now, before) => { if (before != null && now !== before) reload(); });
const body = computed(() => result.value?.body);
const guest = computed(() => Boolean(guestSearch.value) || body.value?.viewer?.method === "guest");
/** Everything on screen's catalog that answers the search, before the list is cut. */
const matches = computed(() => search.value && !guestSearch.value && props.projected ? allMatches(props.projected, props.query, visible.value) : []);
const LIMIT = 50;
const items = computed(() => {
  const data = guestSearch.value;
  if (!data) {
    const answered = body.value?.items ?? [];
    const shown = props.projected;
    if (!shown || !props.query.trim()) return answered;
    // The server answers in id order and stops at fifty, which can leave the best match out. The catalog on screen has them all.
    const best = matches.value.slice(0, LIMIT).map(({ id, kind }) => ({ id, kind, fields: fieldsOf(shown, id) }));
    const held = new Set(best.map(({ id }) => id));
    return [...best, ...answered.filter(({ id }: { id: string }) => !held.has(id))].slice(0, LIMIT);
  }
  const term = props.query.trim().toLowerCase();
  return Object.values(data.catalog).flat().map(id => ({
    id,
    label: data.entitySources?.[id]?.original ?? id,
    fields: data.entityOverview?.[id] ?? {},
  })).filter(({ id, label, fields }) => [id, label, fields.title, fields.displayName, fields.name]
    .some(value => typeof value === "string" && value.toLowerCase().includes(term))).slice(0, 50);
});
const leftOut = ref<HTMLElement>();
const entityLink = (id: string) => "#entity/" + encodeURIComponent(id);
const entries = (record: Record<string, Json> | undefined) => Object.entries(record ?? {});
interface Failure { failures: number; status: string; at: string; retry_after?: string | null; error?: { message?: string } | null }
interface HeldRemoval { missing: number; existing: number; reason: string; at: string }
interface Source { /** Why it ended before it registered. */ not_started?: { message: string; at: string } | null; warnings?: { message: string; at: string }[]; name: string; runtime: string; registered: string | null; last_read: Record<string, Json>; failed_reads?: Record<string, Failure>; held_removals?: Record<string, HeldRemoval> }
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
/** Some sources were not read yet, or nobody has said so far. What is missing may still come. */
const filling = computed(() => props.reading !== 0);
interface Unlisted { prefix: string; kind: string | null; listed_by: string[]; facts_from: string[]; ids: string[] }
/**
 * Things with facts but no page, because the source that lists their kind leaves them out. That can be
 * meant, so they are not counted as problems. While sources are being read, theirs may be next.
 */
const unlisted = computed(() => filling.value ? [] : ((body.value?.unlisted ?? []) as Unlisted[])
  .map(group => ({ ...group, title: group.kind ? kindTitle(props.projected, group.kind) : words(group.prefix) }))
  .sort((a, b) => b.ids.length - a.ids.length));
const LISTED = 200;
/** Registered, never failed and never delivered anything: what it would add is missing. */
const silent = computed(() => search.value || filling.value ? [] : connectors.value.filter(source => !failures(source).length && !source.not_started
  && entries(source.last_read).length && !Object.values(source.last_read).some(Boolean)));
/** It ended before it registered, so nothing of it can be read. */
const stopped = computed(() => search.value ? [] : connectors.value.filter(source => source.not_started));
/** Several can miss the same thing, which is said once. */
const stoppedBy = computed(() => {
  const causes = new Map<string, Source[]>();
  for (const source of stopped.value) causes.set(source.not_started!.message, [...causes.get(source.not_started!.message) ?? [], source]);
  return [...causes];
});
const warned = computed(() => search.value ? [] : connectors.value.filter(source => source.warnings?.length && !failures(source).length));
const failing = computed(() => search.value ? [] : connectors.value.filter(source => failures(source).length));
/** Records that a source no longer reports and that were kept, because they are too many to trust it. */
const held = computed(() => search.value ? [] : connectors.value.flatMap(source =>
  Object.entries(source.held_removals ?? {}).map(([kind, removal]) => ({ source: source.name, kind, removal }))));
/**
 * The kind whose entities a connector's records make, as the catalog calls it. Records are named by what stands
 * before the colon of an entity's id. Where two kinds share that, it does not say which one is meant.
 */
const recordKinds = computed(() => {
  const kinds = new Map<string, string | undefined>();
  for (const [kind, ids] of Object.entries(props.projected?.catalog ?? {})) {
    for (const prefix of new Set(ids.map(id => id.slice(0, id.indexOf(":"))))) kinds.set(prefix, kinds.has(prefix) ? undefined : kindTitle(props.projected, kind));
  }
  return kinds;
});
function recordTitle(record: string) {
  const known = recordKinds.value;
  if (known.has(record) && !known.get(record)) return words(record).replace(/^./, letter => letter.toUpperCase());
  const kind = record.split("-").map(word => word.charAt(0).toUpperCase() + word.slice(1)).join("");
  return known.get(record) ?? kindTitle(props.projected, kind);
}
/** A connector's own page. Its id can name the portal that declares it. */
const connectorIds = computed(() => new Map(Object.values(props.projected?.catalog ?? {}).flat().filter(id => id.startsWith("connector:")).map(id => [id.slice(id.search(/[:/][^:/]*$/) + 1), id])));
/** A connector's reads in one line. The oldest one says how old its data can be. */
function reads(record: Record<string, Json>) {
  const times = Object.values(record);
  const never = times.filter(time => !time).length;
  const oldest = times.filter(Boolean).map(String).sort()[0];
  return [times.length + (times.length === 1 ? " kind" : " kinds"), oldest && "oldest read " + ago(oldest), never && (never === times.length ? "nothing delivered so far" : never + " with nothing read yet")].filter(Boolean).join(" · ");
}
/** Entities that name something the catalog lacks, which the catalog on screen shows more plainly than a dropped relation. */
/** What a source has not listed yet reads as missing, so nothing is said until all of them were read. */
const broken = computed(() => !search.value && !filling.value && props.projected ? brokenEntities(props.projected) : []);
const diagnostics = computed<{ code: string; location: string; message: string }[]>(() => {
  const all = filling.value ? [] : body.value?.diagnostics ?? [];
  const named = broken.value.some(entity => entity.missing.some(item => item.label !== "Owner"));
  return named ? all.filter((item: { code: string }) => item.code !== "relation.dropped") : all;
});
/** The server's message in a reader's words, and the kind whose items it is about. */
function said({ code, location, message }: { code: string; location: string; message: string }) {
  const kind = /^relation (\w+)\./.exec(location)?.[1] ?? /^kinds\[(\w+)\]/.exec(location)?.[1];
  const dropped = code === "relation.dropped" && /^(\d+) of (\d+) edges .*?e\.g\. (.*)$/.exec(message);
  const text = dropped ? `${Number(dropped[1]).toLocaleString()} of ${Number(dropped[2]).toLocaleString()} links lead to nothing in the catalog, for example ${dropped[3]}.` : message;
  return { text, location, kind: kind && catalog.value?.catalog[kind] ? kind : undefined };
}
/** One cause can be found in many places, so each is said once. */
const diagnosed = computed(() => {
  const codes = new Map<string, ReturnType<typeof said>[]>();
  for (const diagnostic of diagnostics.value) codes.set(diagnostic.code, [...codes.get(diagnostic.code) ?? [], said(diagnostic)]);
  return [...codes];
});
const problemCount = computed(() => !search.value && result.value?.status === 200
  ? stoppedBy.value.length + failing.value.length + held.value.length + Number(silent.value.length > 0) + warned.value.length + broken.value.reduce((sum, entity) => sum + entity.missing.length, 0)
    + [body.value.unverified_ownership, diagnosed.value].reduce((sum, list) => sum + (list?.length ?? 0), 0) : 0);
/** What a portal can show beside entities, with the guide that sets it up. */
const OFFERS: Record<string, { title: string; shows: string; guide: string }> = {
  documentation: { title: "Documentation", shows: "a service’s Markdown pages, TechDocs and API definitions.", guide: "https://seikika.com/operators/documentation/" },
  "tool-panels": { title: "Tool panels", shows: "its builds, open pull requests, alerts and incidents from the tools you use.", guide: "https://seikika.com/operators/tool-panels/" },
};
const offered = computed(() => ((body.value?.not_set_up ?? []) as string[]).flatMap(name => OFFERS[name] ?? []));
const searchKey = computed(() => "seikika.grid.search:" + location.pathname + ":" + (props.projected?.portal ?? props.guestReport?.portal ?? ""));
const { grouping: searchGrouping, columnOrder: searchOrder, columnVisibility: searchVisibility, pinned: searchPinned, reset: resetSearch, changed: searchChanged } = useGridView(() => searchKey.value, () => ({
  grouping: [], columnOrder: [], columnVisibility: {}, pinned: ["entity"],
}));

interface SearchRow {
  id: string;
  label: string;
  kind: string;
  description: string;
  kindMeans?: string;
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
  // As the entity's own page has it. A field called owner can hold another system's name for somebody.
  const kind = catalog.value ? Object.entries(catalog.value.catalog).find(([, ids]) => ids.includes(entity.id))?.[0] : entity.kind;
  // Whoever answers for the things without an owner does not own the teams and people.
  const answering = catalog.value && kind !== "Group" && kind !== "User" ? answersFor(catalog.value, entity.id) : undefined;
  const ownerValue = ownership?.owner ?? answering ?? fields.owner;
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
    // What the kind is, for telling apart rows of the same name.
    kindMeans: (kind && catalog.value?.kinds?.[kind]?.description?.replace(/`/g, "").trim().split(/(?<=\.)\s/)[0]) || undefined,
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
/** The kinds among the results, most first, to narrow them by. */
const foundKinds = computed(() => {
  const counts = new Map<string, number>();
  for (const row of searchRows.value) counts.set(row.kind, (counts.get(row.kind) ?? 0) + 1);
  return [...counts].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
});
const onlyKind = keptInPlace("search kind", "");
// Back to an earlier search finds the kind that it was narrowed to.
watch(() => props.query, () => { onlyKind.value = history.state?.kept?.["search kind"] ?? ""; });
const listedRows = computed(() => searchRows.value.filter(row => !onlyKind.value || row.kind === onlyKind.value));
/** Two rows that read the same are told apart by their id. */
const repeated = computed(() => {
  const seen = new Set<string>();
  const twice = new Set<string>();
  for (const row of searchRows.value) (seen.has(row.label) ? twice : seen).add(row.label);
  return twice;
});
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
        <p class="sub">Catalog version <code>{{ body.snapshot }}</code>, worked out in {{ body.recompute_ms < 1000 ? "less than a second" : (body.recompute_ms / 1000).toLocaleString(undefined, { maximumFractionDigits: 1 }) + " seconds" }}</p>
      </template>
    </PageHeader>
    <p v-if="search && !query.trim()">Type a name, or a word from a description, in the search box at the top. The <a href="#catalog">catalog</a> lists everything by kind.</p>
    <PortalStatus v-else-if="!guestSearch && (result?.status !== 200 || (search && pending))" :result="result?.status === 200 ? null : result"
      :loading="search ? 'Searching entities…' : 'Loading operations…'" @retry="reload" />
    <SectionCard v-else-if="search" title="Results" heading="h3">
      <p v-if="!items.length && reading" class="sub" role="status">Nothing that has been read so far matches{{ query ? ` “${query}”` : "" }}.</p>
      <p v-else-if="!items.length" class="sub" role="status">No entities match{{ query ? ` “${query}”` : "" }}. Try fewer or other words, or <a href="#catalog">browse the catalog</a>.</p>
      <p v-else class="sub" role="status">{{ matches.length > items.length ? `The best ${items.length} of ${matches.length.toLocaleString()} matches. Add a word to narrow them` : `${items.length} ${items.length === 1 ? "result" : "results"}${items.length === LIMIT && (reading || !projected) ? ". There may be more matches, so refine your search" : ""}` }}.<template v-if="showSource"> {{ searchHint }}</template></p>
      <p v-if="mixedRoles" class="sub">A result marked Meta-standard scores a standard. Gold there means well-formed, not that the work passed. A result marked Standard scores the work.</p>
      <button v-if="items.length && showSource && searchChanged" type="button" class="portal-reset" @click="resetSearch">Reset columns</button>
      <div v-if="items.length" role="region" aria-label="Search results">
        <div v-if="!showSource && foundKinds.length > 1" class="portal-narrow" role="group" aria-label="Show results of one kind">
          <button type="button" class="sk-button" data-size="sm" :aria-pressed="!onlyKind" @click="onlyKind = ''">All {{ searchRows.length }}</button>
          <button v-for="[kind, count] in foundKinds" :key="kind" type="button" class="sk-button" data-size="sm" :aria-pressed="onlyKind === kind" @click="onlyKind = kind">{{ kind }} {{ count }}</button>
        </div>
        <table v-if="!showSource" class="portal-list">
          <thead><tr><th scope="col">Name</th><th scope="col">Kind</th><th v-if="!guest" scope="col">Owner</th></tr></thead>
          <tbody>
            <tr v-for="row in listedRows" :key="row.id">
              <td><a :href="row.href">{{ row.label }}</a><span v-if="row.description" class="sub">{{ row.description }}</span><code v-if="repeated.has(row.label)" class="sub">{{ row.id }}</code></td>
              <td data-label="Kind">{{ row.kind }}<span v-if="repeated.has(row.label) && row.kindMeans" class="sub">{{ row.kindMeans }}</span><span v-if="row.role" class="sub">{{ ROLE[row.role].label }}</span></td>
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
      <p v-if="reading" class="sub" role="status">{{ reading }} {{ reading === 1 ? "source is" : "sources are" }} still being read. What the catalog lacks is reported here once they are done.</p>
      <p><strong>{{ problemCount ? problemCount + (problemCount === 1 ? " problem" : " problems") + " found" : filling ? "No problems found so far" : "No problems found" }}</strong><template v-if="unlisted.length">. <button type="button" class="link" @click="leftOut?.scrollIntoView(); leftOut?.focus()">Review entities left out of the catalog</button>. Some exclusions may be intentional.</template></p>
      <SectionCard v-if="problemCount" title="Problems" heading="h3">
        <p v-if="failing.length" class="sub">Correct a connector that could not be read where the portal runs. The portal keeps trying, and <code>seikika doctor</code> checks every connector at once.</p>
        <ul class="ops-list">
          <li v-for="[cause, sources] in stoppedBy" :key="'stopped ' + cause"><strong>{{ listed(sources.map(source => source.name), sources.length) }}</strong> could not be started, so nothing {{ sources.length === 1 ? "it adds" : "they add" }} is here. Correct {{ sources.length === 1 ? "its" : "their" }} settings under <code>connectors</code>, or a secret that is not set where the portal runs.
            <div><code>{{ cause }}</code><span class="sub">Tried {{ ago(sources.map(source => source.not_started!.at).sort().at(-1)!) }}.</span></div></li>
          <li v-for="source in failing" :key="'source ' + source.name"><strong>{{ source.name }}</strong> could not be read.
            <div v-for="item in failures(source)" :key="item.message"><details v-if="item.message"><summary>Connector diagnostic</summary><code>{{ item.message }}</code></details><span class="sub">Affects {{ listed([...new Set(item.kinds.map(recordTitle))], 8) }}. Tried {{ ago(item.failure.at) }}{{ item.failure.failures > 1 ? ", " + item.failure.failures + " times in a row" : "" }}.</span></div></li>
          <li v-for="item in held" :key="'held ' + item.source + item.kind"><PortalHeldRemoval v-bind="item" @accepted="reload" /></li>
          <template v-for="entity in broken" :key="'broken ' + entity.id"><li v-for="item in entity.missing" :key="item.label + item.id"><a :href="entityLink(entity.id)">{{ entity.title }}</a> names what is not in the catalog:
            {{ item.label.toLowerCase() }} <code>{{ item.id }}</code>. Correct its source file, or add what is missing.</li></template>
          <li v-for="id in body.unverified_ownership" :key="id"><a :href="entityLink(id)">{{ projected ? titleOf(projected, id) : id }}</a> has an owner that nobody has confirmed. Its page says what is missing.</li>
          <li v-if="silent.length"><strong>{{ listed(silent.map(source => source.name), 5) }}</strong> {{ silent.length === 1 ? "has" : "have" }} delivered nothing so far, so what {{ silent.length === 1 ? "it adds" : "they add" }} is missing. A long job may still be running. Otherwise check that {{ silent.length === 1 ? "it has" : "each has" }} something to read, under <code>connectors</code> in the portal’s <code>seikika.yaml</code>.</li>
          <li v-for="source in warned" :key="'warned ' + source.name"><strong>{{ source.name }}</strong> gave a warning, so something of it may be missing.
            <div v-for="item in source.warnings" :key="item.message"><code>{{ item.message }}</code><span class="sub">Said {{ ago(item.at) }}.</span></div></li>
          <li v-for="[code, found] in diagnosed" :key="code">{{ explain(code).what }} <span class="sub">{{ explain(code).next }}</span>
            <KeptDetails :name="code" summary="Which ones, and where">
              <div v-for="(one, index) in found" :key="index"><p>{{ one.text }}<template v-if="one.kind"> It concerns entities of the kind <a :href="'#catalog/' + encodeURIComponent(one.kind)">{{ kindTitle(projected, one.kind) }}</a>.</template></p><p class="sub">In the portal’s configuration: <code>{{ one.location }}</code></p></div>
              <p v-if="code === 'relation.dropped' && unlisted.length" class="sub">Some of these names may be among those left out of the catalog, below.</p>
              <p class="sub">To search its documentation: <code>{{ code }}</code></p></KeptDetails></li>
        </ul>
      </SectionCard>
      <SectionCard title="Connectors" heading="h3">
        <p v-if="!body.connectors.length" class="sub">No connectors are registered.</p>
        <template v-else>
        <table class="portal-list" aria-label="Connectors">
          <thead><tr><th>Connector</th><th>Last full read</th><th>Runs</th><th>Registered</th></tr></thead>
          <tbody>
            <tr v-for="connector in connectors" :key="connector.name">
              <td><strong><a v-if="connectorIds.has(connector.name)" :href="entityLink(connectorIds.get(connector.name)!)">{{ connector.name }}</a><template v-else>{{ connector.name }}</template></strong> <span v-if="connector.not_started" class="sk-badge" data-tone="danger">Not started</span><span v-else-if="failures(connector).length" class="sk-badge" data-tone="danger">Could not be read</span><span v-else-if="connector.warnings?.length" class="sk-badge" data-tone="warning">Warning</span><span v-else-if="silent.includes(connector)" class="sk-badge" data-tone="warning">Nothing delivered</span></td>
              <td data-label="Last full read"><span v-if="!entries(connector.last_read).length" class="sub">No reads recorded</span><KeptDetails v-else :name="'reads ' + connector.name" :summary="reads(connector.last_read)"><div v-for="[kind, time] in entries(connector.last_read)" :key="kind" :title="kind">{{ recordTitle(kind) }} · <time v-if="time" :datetime="String(time)" :title="String(time)">{{ ago(String(time)) }}</time><template v-else>never</template></div></KeptDetails></td>
              <td data-label="Runs">{{ connector.runtime === "in-image" ? "with the portal" : connector.runtime === "remote" ? "on its own" : connector.runtime }}</td><td data-label="Registered">{{ connector.registered ? ago(connector.registered) : 'Not registered' }}</td>
            </tr>
          </tbody>
        </table>
        </template>
      </SectionCard>
      <SectionCard v-if="unlisted.length" title="Left out of the catalog" heading="h3">
        <p ref="leftOut" tabindex="-1" class="sub">One connector decides which entities of a kind exist. Another reported facts about these, which that connector does not list, so they have no page. Leave it so if that is meant. Otherwise add them where the kind is listed.</p>
        <ul class="ops-list">
          <li v-for="group in unlisted" :key="group.prefix"><strong>{{ group.title }}</strong>: {{ group.ids.length.toLocaleString() }}<template v-if="group.listed_by.length">. <strong>{{ listed(group.listed_by) }}</strong> {{ group.listed_by.length === 1 ? "lists" : "list" }} this kind<template v-if="group.facts_from.length">; facts also come from {{ listed(group.facts_from, 5) }}</template></template>.
            <details><summary>Show {{ group.ids.length > LISTED ? "the first " + LISTED : group.ids.length === 1 ? "it" : "all " + group.ids.length }}</summary><ul class="ops-ids"><li v-for="id in group.ids.slice(0, LISTED)" :key="id"><code>{{ id.slice(id.indexOf(":") + 1) }}</code></li></ul></details></li>
        </ul>
      </SectionCard>
      <SectionCard v-if="offered.length" title="Not set up yet" heading="h3">
        <p class="sub">This portal can show these beside each entity, and its configuration has no rule for them. Leave it so if they are not wanted.</p>
        <ul class="ops-list">
          <li v-for="item in offered" :key="item.title"><strong>{{ item.title }}</strong>: {{ item.shows }} <a :href="item.guide">How to add {{ item.title.toLowerCase() }}</a></li>
        </ul>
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
      <SectionCard :title="'Reads and actions under way (' + body.pending_commands.length + ')'" heading="h3">
        <ul v-if="body.pending_commands.length">
          <li v-for="command in body.pending_commands" :key="command.id"><strong>{{ command.connector }}</strong> {{ command.status === "acked" ? "has started to" : "was asked to" }} {{ command.command === "resync" ? "read everything again" : command.command === "refresh" ? "read again" : words(command.command) }}<template v-if="command.kind ?? command.kinds?.length">: {{ command.kind ?? command.kinds.join(", ") }}</template>. <code class="sub">{{ command.id }}</code></li>
        </ul>
        <p v-else class="sub">Nothing is under way.</p>
      </SectionCard>
    </template>
    <PortalDocSearch v-if="search && projected && !guest" :data="projected" :query="query" :within="visible" :reading="reading" />
  </div>
</template>
