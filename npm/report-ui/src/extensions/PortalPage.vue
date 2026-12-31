<script setup lang="ts">
/** A page that an operator's own module draws, in the portal's frame and under the portal's heading. */
import { ref, watch } from "vue";
import PageHeader from "@seikika/ui/components/PageHeader.vue";
import { usePortalPage } from "./context";
import type { PortalPageProps } from "./contract";
import { formatNumber } from "./number";

/** What the host knows about the page that it opens. */
interface Props {
  /** The page's name, which is also its address. */
  name: string;
  /** The heading over the page. */
  title: string;
  /** Id of the registered component that draws the page. */
  component: string;
  /** The mount's settings from the manifest. */
  with: Record<string, unknown>;
  /** What the page's address carries now. */
  query: Record<string, string>;
  /** Asks the portal as the signed-in reader. */
  fetch: typeof globalThis.fetch;
}
const props = defineProps<Props>();
const emit = defineEmits<{ query: [query: Record<string, string>] }>();
const page = usePortalPage(() => props.component);
const host = ref<HTMLElement>();
const failed = ref(false);

watch(() => [host.value, page.value, props.name, props.query] as const, ([element, extension], _, onCleanup) => {
  failed.value = false;
  if (!element || !extension) return;
  const controller = new AbortController();
  const mount = document.createElement("div");
  onCleanup(() => {
    controller.abort();
    mount.remove();
  });
  element.replaceChildren(mount);
  const { locale, timeZone } = Intl.DateTimeFormat().resolvedOptions();
  const input: PortalPageProps = {
    name: props.name, title: props.title, with: Object.freeze({ ...props.with }), query: Object.freeze({ ...props.query }), locale, timeZone,
    num: formatNumber, fetch: props.fetch,
    setQuery(query) {
      if (!controller.signal.aborted) emit("query", Object.fromEntries(Object.entries(query).filter((entry): entry is [string, string] => Boolean(entry[1]))));
    },
  };
  try {
    const result: unknown = extension.mount(mount, Object.freeze(input), controller.signal);
    if (result === false) throw new Error("The component declined to mount");
    if (result !== undefined) {
      if (result instanceof Promise) void result.catch(() => {});
      throw new Error("A mount must finish synchronously");
    }
  } catch (error) {
    controller.abort();
    mount.remove();
    failed.value = true;
    console.warn("Cannot draw the portal page:", extension.id, error);
  }
}, { flush: "post", immediate: true });
</script>

<template>
  <div class="view">
    <PageHeader heading="h2" :title="title" />
    <p v-if="page === undefined" class="sub" role="status">Loading {{ title }}…</p>
    <div v-else-if="page === null || failed" class="portal-problem" role="alert">
      <p>This page could not be opened. {{ page === null ? `No loaded module has the component ${component}.` : `Its component ${component} failed.` }} The browser's console has the details.</p>
    </div>
    <div v-show="page && !failed" ref="host" :data-portal-page="name" />
  </div>
</template>
