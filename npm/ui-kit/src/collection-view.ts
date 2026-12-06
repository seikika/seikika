import { ref, watch, type Ref } from "vue";

/** How a collection is drawn: one card per item, or one row per item in the data grid. */
export type CollectionLayout = "cards" | "grid";

/** The layouts a reader can switch between, with the words the switch shows. */
export const COLLECTION_LAYOUTS: { value: CollectionLayout; label: string }[] = [
  { value: "cards", label: "Cards" },
  { value: "grid", label: "Grid" },
];

/** Whether a value names a layout, such as a `view` query parameter. */
export function isCollectionLayout(value: unknown): value is CollectionLayout {
  return value === "cards" || value === "grid";
}

/**
 * The layout of one collection, remembered per key in local storage. `requested` wins when it names
 * a layout, so a shared link opens as it was sent.
 */
export function useCollectionLayout(key: () => string, fallback: CollectionLayout = "cards", requested?: () => unknown): Ref<CollectionLayout> {
  const storage = () => "seikika.collection.v1:" + key();
  const read = (): CollectionLayout => {
    const asked = requested?.();
    if (isCollectionLayout(asked)) return asked;
    try {
      const saved = localStorage.getItem(storage());
      if (isCollectionLayout(saved)) return saved;
    } catch { /* Storage can be unavailable; the fallback still works. */ }
    return fallback;
  };
  const layout = ref<CollectionLayout>(read());
  watch(() => [key(), requested?.()], () => { layout.value = read(); });
  watch(layout, value => {
    try { localStorage.setItem(storage(), value); } catch { /* Memory keeps the choice for this page. */ }
  });
  return layout;
}
