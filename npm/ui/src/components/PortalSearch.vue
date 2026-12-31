<script setup lang="ts">
/** The portal's search box: entities, pages and API operations are suggested while the reader types. */
import { computed, onUnmounted, ref, watch } from "vue";
import type { ReportData } from "@seikika/astro-report/types";
import { findActions, findEntities } from "../catalog";
import { documentHref } from "../document-nodes";
import { usePortalApi } from "../requests";

const props = defineProps<{ data?: ReportData; guest?: boolean; within?: ReadonlySet<string> | null }>();
const query = defineModel<string>({ required: true });
const api = usePortalApi();

interface Option { key: string; title: string; type?: string; note: string; href: string }
interface Found { type: string; entity: string; entityTitle: string; path: string; pageTitle: string; focus?: string; title: string; excerpt: { text: string }[] }
const documents = ref<Found[]>([]);
const open = ref(false);
const active = ref(-1);
const field = ref<HTMLInputElement>();
const term = computed(() => query.value.trim());

let timer: ReturnType<typeof setTimeout> | undefined;
let request: AbortController | undefined;
// Entities are in the page already. Documentation is asked for once the reader pauses.
watch(term, (text) => {
  clearTimeout(timer);
  request?.abort();
  active.value = -1;
  if (!text || props.guest) { documents.value = []; return; }
  // An address with a search in it fills the box, and nobody is waiting for suggestions then.
  if (document.activeElement !== field.value) return;
  timer = setTimeout(async () => {
    request = new AbortController();
    const { signal } = request;
    const response = await api("/v1/search?" + new URLSearchParams({ q: text, type: "page,operation", limit: "5" }), { signal }).catch(() => null);
    if (signal.aborted) return;
    const items: Found[] = response?.status === 200 ? response.body?.items ?? [] : [];
    documents.value = props.within ? items.filter(item => props.within!.has(item.entity)) : items;
  }, 150);
});
onUnmounted(() => { clearTimeout(timer); request?.abort(); });

const everything = computed(() => "#search?" + new URLSearchParams({ q: term.value }));
const options = computed<Option[]>(() => {
  if (!term.value || !props.data) return [];
  const entities = findEntities(props.data, term.value, 6, props.within)
    .map(({ id, title, kind, detail }) => ({ key: id, title, type: kind, note: detail, href: "#entity/" + encodeURIComponent(id) }));
  const actions = props.guest ? [] : findActions(props.data, term.value).map(({ id, title, detail, href, wished }) => ({ key: "action " + id, title, type: "Create and request", note: detail, href, wished }));
  const pages = documents.value.map(item => ({
    key: item.entity + " " + item.path + " " + (item.focus ?? ""), title: item.title,
    type: item.type === "operation" ? "API operation" : "Document",
    note: (item.type === "operation" ? item.excerpt.map(run => run.text).join("") + " · " : "") + [...new Set([item.pageTitle, item.entityTitle])].filter(name => name !== item.title).join(" · "),
    href: documentHref(item.entity, item.path, item.focus),
  }));
  return [...actions.filter(action => action.wished), ...entities, ...actions.filter(action => !action.wished), ...pages, { key: "all", title: "See all results", note: "for “" + term.value + "”", href: everything.value }];
});
const shown = computed(() => open.value && options.value.length > 0);

function follow(href: string) {
  open.value = false;
  field.value?.blur();
  location.hash = href;
}
function submit() {
  if (!term.value) return;
  follow(shown.value && options.value[active.value] ? options.value[active.value].href : everything.value);
}
function move(event: KeyboardEvent, by: number) {
  if (!options.value.length) return;
  event.preventDefault();
  open.value = true;
  const count = options.value.length;
  active.value = active.value < 0 ? (by > 0 ? 0 : count - 1) : (active.value + by + count) % count;
}
function close(event: KeyboardEvent) {
  if (!shown.value) return;
  event.preventDefault();
  open.value = false;
  active.value = -1;
}
</script>

<template>
  <form role="search" class="portal-search" @submit.prevent="submit" @focusout="open = false">
    <input ref="field" v-model="query" type="search" role="combobox" autocomplete="off" aria-label="Search" aria-autocomplete="list"
      aria-controls="portal-suggestions" :aria-expanded="shown" :aria-activedescendant="shown && active >= 0 ? 'portal-suggestion-' + active : undefined"
      :placeholder="guest ? 'Search entities' : 'Search entities, docs and APIs'"
      @input="open = true" @click="open = true" @keydown.down="move($event, 1)" @keydown.up="move($event, -1)" @keydown.esc="close" />
    <button type="submit" class="sk-button" :disabled="!term">Search</button>
    <p class="sr" role="status">{{ shown ? options.length + (options.length === 1 ? " suggestion" : " suggestions") : "" }}</p>
    <ul v-show="shown" id="portal-suggestions" role="listbox" aria-label="Suggestions">
      <li v-for="(option, at) in options" :id="'portal-suggestion-' + at" :key="option.key" role="option" :aria-selected="at === active"
        @mousedown.prevent @mousemove="active = at" @click="follow(option.href)">
        <span>{{ option.title }}</span>{{ " " }}<small><b v-if="option.type">{{ option.type }}</b>{{ option.type && option.note ? " · " : "" }}{{ option.note }}</small>
      </li>
    </ul>
  </form>
</template>
