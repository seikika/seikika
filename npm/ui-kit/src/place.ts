import { ref, watch, type Ref } from "vue";

/**
 * A value that belongs to the reader's place, such as the text in a search box. It is kept with the
 * browser's history entry, so going back finds it as it was, while a new visit starts from `initial`.
 * `key` names it among the values of one page. Values must survive `JSON.stringify`.
 */
export function keptInPlace<T>(key: string, initial: T): Ref<T> {
  const state = typeof history === "undefined" ? undefined : history.state as { kept?: Record<string, T> } | null;
  const value = ref(state?.kept?.[key] ?? initial) as Ref<T>;
  watch(value, now => {
    const kept = { ...history.state?.kept, [key]: JSON.parse(JSON.stringify(now)) };
    history.replaceState({ ...history.state, kept }, "");
  }, { deep: true });
  return value;
}
