<script setup lang="ts">
/**
 * Read how a component works or what its API accepts, beside its catalog entry.
 * @pageId docs
 * @entry
 * @audience contributor
 * @task read-documentation
 * @alternative search - Search finds a page from its words; this opens an entity's pages in the order its owners gave them.
 */
import { computed, nextTick, watch } from "vue";
import PageHeader from "@seikika/ui/components/PageHeader.vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import type { ReportData } from "@seikika/astro-report/types";
import { lifecycleTone, words } from "@seikika/ui/entity";
import { keptInPlace } from "@seikika/ui/place";
import { lifecycleOf } from "../attention";
import { kindTitle, ownerOf, titleOf } from "../catalog";
import { usePortalRequest } from "../requests";
import DocumentNodes, { anchorId, documentHref, plainText, type DocumentNode } from "../document-nodes";
import ApiReference from "./ApiReference.vue";
import KeptDetails from "./KeptDetails.vue";
import PortalStatus from "./PortalStatus.vue";

const props = defineProps<{ entity: string; data: ReportData; page: string; focus: string; reading?: number; snapshot?: string | number | null }>();
interface Listed { path: string; title: string; section: string[]; format: string; status?: string; date?: string }
interface Property { name: string; value: DocumentNode[] }
interface Documented { entity: string; title: string; kind: string; documents: number; first: string }

/** Whom to ask when the page is wrong, and whether the thing it describes is still in use. */
const owner = computed(() => ownerOf(props.data, props.entity) ?? props.data.views?.[props.entity]?.owner?.owner ?? undefined);
const lifecycle = computed(() => lifecycleOf(props.data, props.entity));

const base = computed(() => "/v1/entities/" + encodeURIComponent(props.entity) + "/docs");
const { result: index, reload: reloadIndex } = usePortalRequest(() => props.entity ? base.value : "/v1/docs", { retryUnavailable: true });
const items = computed<Listed[]>(() => props.entity && index.value?.status === 200 ? index.value.body.items : []);
const entities = computed<Documented[]>(() => !props.entity && index.value?.status === 200 ? index.value.body.items : []);
/** By kind, and the most written about first, so one handbook is not lost among many short READMEs. */
const shelves = computed(() => {
  const kinds = [...new Set(entities.value.map(item => item.kind))].map(kind => {
    const of = entities.value.filter(item => item.kind === kind)
      .sort((a, b) => b.documents - a.documents || a.title.localeCompare(b.title));
    return { kind, title: kindTitle(props.data, kind), items: of, most: of[0].documents, of: props.data.catalog[kind]?.length ?? 0 };
  });
  return kinds.sort((a, b) => b.most - a.most || a.title.localeCompare(b.title));
});
const path = computed(() => props.page || items.value[0]?.path || "");
const isApi = computed(() => items.value.find(item => item.path === path.value)?.format === "openapi");
const { result: page, reload } = usePortalRequest(() => {
  if (!props.entity || !path.value || !index.value) return null;
  const operation = isApi.value && props.focus ? "?" + new URLSearchParams({ operation: props.focus }) : "";
  return base.value + "/" + path.value.split("/").map(encodeURIComponent).join("/") + operation;
}, { retryUnavailable: true });
const body = computed(() => page.value?.status === 200 ? page.value.body : null);

/** Pages with the same section share its heading, at the place of the first one. */
const sections = computed(() => {
  const out: { title: string; items: Listed[] }[] = [];
  for (const item of items.value) {
    const title = item.section.join(" / ");
    const held = out.find(section => section.title === title);
    if (held) held.items.push(item);
    else out.push({ title, items: [item] });
  }
  return out;
});
/** A short list is shown whole; in a long one only the reader's own section starts open. */
const LONG = 30;
/** What the reader opened or closed stays so when they come back to this page. */
const toggled = keptInPlace<Record<string, boolean>>("sections", {});
function toggle(section: { title: string; items: Listed[] }, event: Event) {
  const { open } = event.target as HTMLDetailsElement;
  if (section.title && open !== startsOpen(section)) toggled.value[section.title] = open;
}
const startsOpen = (section: { title: string; items: Listed[] }) => toggled.value[section.title] ??
  (!section.title || items.value.length <= LONG || section.items.some(item => item.path === path.value));
// On a phone the list would push the page off the screen.
const wide = matchMedia("(min-width: 761px)").matches;
/** The page's title is shown above it, so a first heading that repeats it is left out. */
const nodes = computed<DocumentNode[]>(() => {
  const all = (body.value?.body ?? []) as DocumentNode[];
  const [first] = all;
  return first?.type === "heading" && first.level === 1 && plainText(first.children).trim() === body.value?.title ? all.slice(1) : all;
});
/** What stands beside the title is not repeated, unless it leads somewhere. */
const properties = computed(() => ((body.value?.properties ?? []) as Property[]).filter(({ name, value }) =>
  !["status", "date"].includes(name.toLowerCase()) || JSON.stringify(value).includes('"link"')));
/** Whether a decision still holds. A status that is not one of a decision's has no tone. */
const statusTone = (status: string) => /^(superseded|deprecated|rejected|obsolete|replaced)\b/i.test(status) ? "warning" : /^(accepted|approved)\b/i.test(status) ? "success" : "neutral";
const contents = computed(() => ((body.value?.contents ?? []) as { level: number; id: string; title: string }[]).filter(item => item.level <= 3));
const at = computed(() => items.value.findIndex(item => item.path === path.value));
const previous = computed(() => at.value > 0 ? items.value[at.value - 1] : null);
const next = computed(() => at.value >= 0 ? items.value[at.value + 1] : null);

watch([body, () => props.focus], async ([shown, focus]) => {
  if (!shown || !focus || isApi.value) return;
  await nextTick();
  // A change of address first brings the reader to the page's title.
  await new Promise(resolve => requestAnimationFrame(resolve));
  // Back returns to where the reader was, which can be far from the section.
  if (typeof history.state?.y === "number" && scrollY > 0) return;
  toSection(focus);
});
function toSection(focus: string) {
  const heading = document.getElementById(anchorId(focus));
  heading?.scrollIntoView();
  heading?.focus({ preventScroll: true });
}
watch(() => props.snapshot, (_, before) => {
  if (before == null) return;
  reloadIndex();
  reload();
});
</script>

<template>
  <div class="view">
    <template v-if="!entity">
      <PageHeader heading="h2" title="Documentation" />
      <PortalStatus v-if="index?.status !== 200" :result="index" loading="Loading documentation…" @retry="reloadIndex" />
      <SectionCard v-else title="What has documentation" heading="h3">
        <p v-if="!entities.length && reading == null" class="sub" role="status">Loading documentation…</p>
        <p v-else-if="!entities.length && reading" class="sub" role="status">No documentation has been read yet. The list fills in by itself.</p>
        <p v-else-if="!entities.length" class="sub">No documentation is available to you. Portal operators add it with a kind's <code>documents</code> rules. <a href="https://seikika.com/operators/documentation/">How to add documentation</a></p>
        <p v-if="entities.length" class="sub">The pages that the portal shows for each entity. The <a href="#catalog">catalog</a> lists every entity, also those without pages.</p>
        <template v-for="shelf in shelves" :key="shelf.kind">
          <h4>{{ shelf.title }} <small class="sub">{{ shelf.of > shelf.items.length ? `${shelf.items.length} of ${shelf.of.toLocaleString()} have pages` : shelf.items.length }}</small></h4>
          <ul class="docs-entities">
            <li v-for="item in shelf.items" :key="item.entity">
              <a :href="documentHref(item.entity)">{{ item.title }}</a>
{{ " " }}<span class="sub">{{ item.documents }} {{ item.documents === 1 ? "page" : "pages" }}</span>
            </li>
          </ul>
        </template>
      </SectionCard>
    </template>
    <template v-else>
      <PageHeader heading="h2" :title="body?.title ?? 'Documentation'">
        <template #meta>
          <p class="sub"><a href="#docs">Documentation</a> · <a :href="'#entity/' + encodeURIComponent(entity)">{{ titleOf(data, entity) }}</a><template v-if="lifecycle"> · <span :class="{ 'sk-badge': lifecycleTone(lifecycle) }" :data-tone="lifecycleTone(lifecycle)">{{ words(lifecycle) }}</span></template><template v-if="owner"> · Owned by <a :href="'#entity/' + encodeURIComponent(owner)">{{ titleOf(data, owner) }}</a></template><template v-if="body?.status"> · <span class="sk-badge" :data-tone="statusTone(body.status)">{{ body.status }}</span></template><template v-if="body?.date"> · {{ body.date }}</template><template v-if="body?.source"> · <a :href="body.source" rel="noopener noreferrer">Source</a></template></p>
        </template>
      </PageHeader>
      <PortalStatus v-if="index?.status !== 200" :result="index" loading="Loading documentation…" :missing="reading ? 'This has not been read yet. The page fills in by itself.' : 'Nothing in the catalog you can see has this address. It may have been renamed. Search, or choose from the list of documentation.'" @retry="reloadIndex" />
      <p v-else-if="!items.length" class="sub" role="status">This entity has no documentation available to you.</p>
      <div v-else class="docs-layout">
        <nav aria-label="Pages">
          <details :open="wide">
            <summary>Pages</summary>
            <component :is="section.title ? 'details' : 'div'" v-for="(section, position) in sections" :key="position" :open="startsOpen(section) || undefined" @toggle="toggle(section, $event)">
              <summary v-if="section.title" class="docs-section">{{ section.title }}</summary>
              <ul>
                <li v-for="item in section.items" :key="item.path">
                  <a :href="documentHref(entity, item.path)" :aria-current="item.path === path ? 'page' : undefined">{{ item.title }}</a>
                  <small v-if="item.status || item.date" class="docs-standing"><span v-if="item.status" class="sk-badge" :data-tone="statusTone(item.status)">{{ item.status }}</span>{{ " " }}{{ item.date }}</small>
                </li>
              </ul>
            </component>
          </details>
        </nav>
        <PortalStatus v-if="!body" :result="page" loading="Loading page…" missing="This page is not in the documentation. It may have been renamed. Choose another page from the list." @retry="reload" />
        <article v-else class="doc-page" :aria-label="body.title">
          <p v-if="body.error" class="portal-problem" role="status">This definition could not be read as OpenAPI: {{ body.error }}. Its text is below.</p>
          <ApiReference v-if="body.api || body.operation" :entity="entity" :page="path" :api="body.api" :operation="body.operation" />
          <pre v-else-if="body.text !== undefined" tabindex="0"><code>{{ body.text }}</code></pre>
          <template v-else>
            <dl v-if="properties.length" class="docs-properties">
              <div v-for="property in properties" :key="property.name"><dt>{{ words(property.name) }}</dt><dd><DocumentNodes :nodes="property.value" :entity="entity" :page="path" /></dd></div>
            </dl>
            <KeptDetails v-if="contents.length > 2" :key="entity + ' ' + path" name="contents" summary="On this page" class="docs-contents">
              <ul><li v-for="item in contents" :key="item.id" :data-level="item.level"><a :href="documentHref(entity, path, item.id)" @click="item.id === focus && toSection(focus)">{{ item.title }}</a></li></ul>
            </KeptDetails>
            <DocumentNodes :nodes="nodes" :entity="entity" :page="path" />
          </template>
          <nav v-if="previous || next" class="docs-turn" aria-label="Next and previous pages">
            <a v-if="previous" :href="documentHref(entity, previous.path)">Previous: {{ previous.title }}</a>
            <a v-if="next" :href="documentHref(entity, next.path)">Next: {{ next.title }}</a>
          </nav>
        </article>
      </div>
    </template>
  </div>
</template>
