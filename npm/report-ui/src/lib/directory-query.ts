import { computed, ref, watch } from "vue";
import { hrefTo, replaceRoute } from "./nav";
import type { Query } from "./routes";

// Typing edits this entry in place. Discrete selections and pagination
// are links so Back, reload and saved views recover the same population.
export function directoryQuery(path: () => string, query: () => Query) {
  const search = ref("");
  watch(query, q => { search.value = q.q || ""; }, { immediate: true });
  function route(changes: Record<string,string>) {
    const params = new URLSearchParams({ scope: "", ...query(), q: search.value, page: "", ...changes });
    for (const key of [...params.keys()]) if (key !== "scope" && !params.get(key)) params.delete(key);
    return path() + "?" + params;
  }
  const text = computed({
    get: () => search.value,
    set(value: string) {
      search.value = value;
      replaceRoute(route({}));
    },
  });
  const page = computed(() => search.value === (query().q || "") ? query().page : undefined);
  return { text, page, change: (changes: Record<string,string>) => hrefTo(route(changes)) };
}
