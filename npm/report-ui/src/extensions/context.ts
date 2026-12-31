import { computed, inject, onMounted, provide, ref, shallowRef, watchEffect, type ComputedRef, type InjectionKey, type Ref } from "vue";
import type { CatalogExtension, CatalogExtensionSource } from "./contract";
import { createCatalogRegistry } from "./registry";

const key: InjectionKey<{
  registry: ComputedRef<ReturnType<typeof createCatalogRegistry>>;
  request: () => void;
  /** Whether everything that was asked for is here, or could not be loaded. */
  settled: Ref<boolean>;
  ask?: typeof globalThis.fetch;
}> = Symbol("Seikika catalog registry");

/** `ask` sends a component's requests as the reader. A report without a portal has none. */
export function provideCatalogRegistry(source: () => CatalogExtensionSource | undefined, ask?: typeof globalThis.fetch) {
  const requested = ref(false);
  const loaded = shallowRef<readonly CatalogExtension[]>();
  const settled = ref(false);
  watchEffect(onCleanup => {
    const current = source();
    if (typeof current !== "function") {
      loaded.value = current;
      settled.value = true;
      return;
    }
    loaded.value = undefined;
    settled.value = false;
    if (!requested.value) return;
    let active = true;
    onCleanup(() => { active = false; });
    Promise.resolve().then(current).then(entries => {
      if (active) loaded.value = entries;
    }).catch(error => {
      if (active) console.warn("Cannot load Seikika catalog extensions", error);
    }).finally(() => { if (active) settled.value = true; });
  });
  const request = () => { requested.value = true; };
  provide(key, {
    registry: computed(() => createCatalogRegistry(loaded.value)),
    request,
    settled,
    ask,
  });
  return request;
}

/** The registry, loading a lazy extension module once the calling component mounts. */
export function useCatalogRegistry() {
  const context = inject(key, undefined);
  if (context) onMounted(context.request);
  return context?.registry;
}

/** Whether the extension modules are here, or could not be loaded. Until then, a component that is not found may still come. */
export function useCatalogSettled() {
  return inject(key, undefined)?.settled;
}

/** A page of the portal's own by its component's id, `undefined` while it loads and `null` when no module has it. */
export function usePortalPage(id: () => string) {
  const context = inject(key, undefined);
  if (context) onMounted(context.request);
  return computed(() => context?.registry.value.portalPage(id()) ?? (context && !context.settled.value ? undefined : null));
}

/** What sends a component's requests as the reader, where there is a portal to ask. */
export function useExtensionFetch() {
  return inject(key, undefined)?.ask;
}

/** The registry as loaded so far, without asking for the module: for components on every route,
 * so a catalog listing never loads the detail components. */
export function peekCatalogRegistry() {
  return inject(key, undefined)?.registry;
}
