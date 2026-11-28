<script setup lang="ts">
import { ref, watch } from "vue";
import { catalogRegions, type CatalogExtension, type FieldProps } from "./contract";

const props = defineProps<{
  extension: CatalogExtension;
  entityId: string;
  kind: string;
  field?: string;
  value?: FieldProps["value"];
}>();
function completeLayout(mount: HTMLElement) {
  const slots = [...mount.querySelectorAll("slot")];
  const names = slots.filter(slot => slot instanceof HTMLSlotElement && !slot.parentElement?.closest("slot"))
    .map(slot => slot.name);
  return slots.length === catalogRegions.length && catalogRegions.every(name => names.includes(name));
}

const host = ref<HTMLElement>();
watch(() => [host.value, props.extension, props.entityId, props.kind, props.field, props.value] as const,
  ([element, extension, entityId, kind, field, value], _, onCleanup) => {
    if (!element) return;
    const layout = extension.target === "layout";
    const shadow = element.shadowRoot ?? element.attachShadow({ mode: "open" });
    const mount = document.createElement(layout ? "div" : "span");
    const controller = new AbortController();
    const restore = () => {
      controller.abort();
      shadow.adoptedStyleSheets = [];
      const names = layout ? catalogRegions : [""];
      shadow.replaceChildren(...names.map(name => Object.assign(document.createElement("slot"), { name })));
    };
    onCleanup(restore);
    shadow.replaceChildren(mount);
    const { locale, timeZone } = Intl.DateTimeFormat().resolvedOptions();
    const context = { entityId, kind, locale, timeZone };
    try {
      const result: unknown = extension.target === "layout"
        ? extension.mount(mount, Object.freeze(context), controller.signal)
        : extension.mount(mount, Object.freeze({ ...context, field: field!, value: value! }), controller.signal);
      if (result === false) return restore();
      if (result !== undefined) {
        // Observe a rejected async mount even when its author omitted the contract types.
        if (result instanceof Promise) void result.catch(() => {});
        throw new Error("A mount must finish synchronously");
      }
      if (!mount.childElementCount && !mount.textContent?.trim()) throw new Error("Empty mount");
      if (layout) {
        if (!completeLayout(mount)) throw new Error("Expected one native slot for each catalog region");
        // Stateful layouts may rerender after their initial synchronous mount.
        const observer = new MutationObserver(() => {
          if (!completeLayout(mount)) {
            restore();
            console.warn("Restored catalog regions after an invalid layout update:", extension.id);
          }
        });
        observer.observe(mount, { childList: true, subtree: true, attributes: true, attributeFilter: ["name"] });
        controller.signal.addEventListener("abort", () => observer.disconnect(), { once: true });
      }
    } catch (error) {
      restore();
      console.warn("Falling back from Seikika catalog extension:", extension.id, error);
    }
  }, { flush: "post", immediate: true });
</script>

<template>
  <component :is="extension.target === 'field' ? 'span' : 'div'" ref="host" :data-catalog-extension="extension.id"><slot /></component>
</template>
