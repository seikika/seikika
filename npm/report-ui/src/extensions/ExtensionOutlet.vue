<script setup lang="ts">
import { ref, watch } from "vue";
import { useExtensionFetch } from "./context";
import { formatNumber } from "./number";
import { catalogRegions, type CatalogExtension, type EntityViewProps, type FieldProps } from "./contract";

const props = defineProps<{
  extension: CatalogExtension;
  entityId: string;
  kind: string;
  field?: string;
  value?: FieldProps["value"];
  /** Version 2: the entity's fields and view facts. */
  entity?: Pick<EntityViewProps, "fields" | "view">;
  /** A block's parameters, `${…}` filled in by the core. */
  params?: Record<string, unknown>;
  /** A page's section ids, one native slot each. */
  sections?: readonly string[];
}>();
const emit = defineEmits<{ hide: [] }>();
const ask = useExtensionFetch();
/** The native slots a layout or page must render: v1's four regions, or the page's sections. */
const slotNames = (extension: CatalogExtension, sections: readonly string[] = []) =>
  extension.target === "layout" ? catalogRegions : extension.target === "page" ? sections : [""];
function complete(mount: HTMLElement, names: readonly string[]) {
  const slots = [...mount.querySelectorAll("slot")];
  const rendered = slots.filter(slot => slot instanceof HTMLSlotElement && !slot.parentElement?.closest("slot"))
    .map(slot => slot.name);
  return slots.length === names.length && names.every(name => rendered.includes(name));
}
const empty = (mount: HTMLElement) => !mount.childElementCount && !mount.textContent?.trim();
/** A frozen copy, so an extension cannot change the report the rest of the page reads. Report
 * data is JSON, and a JSON copy also unwraps nested reactive proxies. */
function sealed<T>(value: T): T {
  const copy = JSON.parse(JSON.stringify(value)) as T;
  const freeze = (v: unknown) => {
    if (v && typeof v === "object" && !Object.isFrozen(v)) {
      Object.freeze(v);
      Object.values(v).forEach(freeze);
    }
  };
  freeze(copy);
  return copy;
}
/** What a mount receives: v1 keeps its props; v2 adds fields, view facts and helpers. */
function mountProps(extension: CatalogExtension, context: Record<string, unknown>, signal: AbortSignal) {
  if (extension.target === "field") return { ...context, field: props.field!, value: props.value! };
  if (extension.target === "layout") return context;
  const v2 = { ...context, ...sealed({ fields: props.entity?.fields ?? {}, view: props.entity?.view ?? {} }), num: formatNumber, ...(ask ? { fetch: ask } : {}) };
  return extension.target === "block" ? { ...v2, params: sealed(props.params ?? {}), hide: () => { if (!signal.aborted) emit("hide"); } } : { ...v2, sections: sealed([...props.sections ?? []]) };
}

const host = ref<HTMLElement>();
// Remount when what the extension reads changes, not when a parent rebuilds an equal object.
const contents = () => JSON.stringify([props.entity ?? null, props.params ?? null, props.sections ?? null]);
watch(() => [host.value, props.extension, props.entityId, props.kind, props.field, props.value, contents()] as const,
  ([element, extension, entityId, kind], _, onCleanup) => {
    const sections = props.sections;
    if (!element) return;
    const layout = extension.target === "layout" || extension.target === "page";
    const names = slotNames(extension, sections);
    const shadow = element.shadowRoot ?? element.attachShadow({ mode: "open" });
    const mount = document.createElement(extension.target === "field" ? "span" : "div");
    const controller = new AbortController();
    const restore = () => {
      controller.abort();
      shadow.adoptedStyleSheets = [];
      shadow.replaceChildren(...names.map(name => Object.assign(document.createElement("slot"), { name })));
    };
    // A block has no standard view behind it, so it goes with its heading.
    const fall = (error: unknown) => {
      restore();
      console.warn("Falling back from Seikika catalog extension:", extension.id, error);
      if (extension.target === "block") emit("hide");
    };
    onCleanup(restore);
    shadow.replaceChildren(mount);
    const { locale, timeZone } = Intl.DateTimeFormat().resolvedOptions();
    const context = { entityId, kind, locale, timeZone };
    try {
      // Each target's mount takes its own props, which mountProps builds for it.
      const result: unknown = (extension.mount as (element: HTMLElement, props: unknown, signal: AbortSignal) => unknown)(
        mount, Object.freeze(mountProps(extension, context, controller.signal)), controller.signal);
      if (result === false) {
        restore();
        if (extension.target === "block") emit("hide");
        return;
      }
      if (result !== undefined) {
        // Observe a rejected async mount even when its author omitted the contract types.
        if (result instanceof Promise) void result.catch(() => {});
        throw new Error("A mount must finish synchronously");
      }
      if (empty(mount)) {
        if (extension.target !== "block") throw new Error("Empty mount");
        // A framework may draw a moment after `mount` returns, as React does.
        const late = setTimeout(() => { if (empty(mount)) fall(new Error("Empty mount")); }, 1000);
        controller.signal.addEventListener("abort", () => clearTimeout(late), { once: true });
      }
      if (layout) {
        if (!complete(mount, names)) throw new Error(extension.target === "page"
          ? "Expected one native slot for each section of the page" : "Expected one native slot for each catalog region");
        // Stateful layouts may rerender after their initial synchronous mount.
        const observer = new MutationObserver(() => {
          if (!complete(mount, names)) {
            restore();
            console.warn("Restored catalog regions after an invalid layout update:", extension.id);
          }
        });
        observer.observe(mount, { childList: true, subtree: true, attributes: true, attributeFilter: ["name"] });
        controller.signal.addEventListener("abort", () => observer.disconnect(), { once: true });
      }
    } catch (error) {
      fall(error);
    }
  }, { flush: "post", immediate: true });
</script>

<template>
  <component :is="extension.target === 'field' ? 'span' : 'div'" ref="host" :data-catalog-extension="extension.id"><slot /></component>
</template>
