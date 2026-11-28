import { computed, inject, onMounted, provide, ref, shallowRef, watchEffect, type ComputedRef, type InjectionKey } from "vue";
import type { CatalogExtension, CatalogExtensionSource } from "./contract";
import { createCatalogRegistry } from "./registry";

const key: InjectionKey<{
  registry: ComputedRef<ReturnType<typeof createCatalogRegistry>>;
  request: () => void;
}> = Symbol("Seikika catalog registry");

export function provideCatalogRegistry(source: () => CatalogExtensionSource | undefined) {
  const requested = ref(false);
  const loaded = shallowRef<readonly CatalogExtension[]>();
  watchEffect(onCleanup => {
    const current = source();
    if (typeof current !== "function") {
      loaded.value = current;
      return;
    }
    loaded.value = undefined;
    if (!requested.value) return;
    let active = true;
    onCleanup(() => { active = false; });
    Promise.resolve().then(current).then(entries => {
      if (active) loaded.value = entries;
    }).catch(error => {
      if (active) console.warn("Cannot load Seikika catalog extensions", error);
    });
  });
  const request = () => { requested.value = true; };
  provide(key, {
    registry: computed(() => createCatalogRegistry(loaded.value)),
    request,
  });
  return request;
}

export function useCatalogRegistry() {
  const context = inject(key, undefined);
  if (context) onMounted(context.request);
  return context?.registry;
}
