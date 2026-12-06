import { ref, watch, type Ref } from "vue";
import { useCollectionLayout, type CollectionLayout } from "@seikika/ui/collection-view";
import { currentRoute, replaceRoute } from "./nav";
import type { Route } from "./routes";

/**
 * The cards-or-grid choice of one list page. A `?view=` in the address wins, so a shared link opens as
 * sent; otherwise the reader's last choice for this list. Switching writes `?view=` back to the address.
 */
export function useListLayout(route: () => Route, list: string | (() => string), fallback: CollectionLayout = "cards", active: () => boolean = () => true): Ref<CollectionLayout> {
  const layout = useCollectionLayout(typeof list === "string" ? () => list : list, fallback, () => route().query?.view);
  watch(layout, value => {
    // A component that shows the list in only some of its modes writes nothing in the others.
    if (!active()) return;
    const [path, query] = currentRoute().slice(1).split("?", 2);
    const params = new URLSearchParams(query);
    if (params.get("view") === value) return;
    params.set("view", value);
    replaceRoute(path + "?" + params);
  });
  return layout;
}

/**
 * The search text of one list page. It follows the address's `?q=` and starts again when the reader
 * moves to the other side of the list, since the page component is reused between them.
 */
export function useListQuery(route: () => Route): Ref<string> {
  const query = ref(route().query?.q ?? "");
  watch(() => (route().query?.role ?? "") + "\u0000" + (route().query?.q ?? ""), () => { query.value = route().query?.q ?? ""; });
  return query;
}
