import { inject, ref, shallowRef, watch, type InjectionKey } from "vue";
import { portalClient, type ApiResult, type PortalApi } from "./api";

// Only explicitly constructed, reader-facing failures are surfaced by the request hook.
export class PortalRequestError extends Error {
  constructor(public title: string, public detail: string) {
    super(detail);
  }
}

export const portalApi: InjectionKey<PortalApi> = Symbol("portal API");

export function usePortalApi() {
  return inject(portalApi, portalClient, true);
}

export function usePortalRequest(
  path: () => string | null,
  options: { retryUnavailable?: boolean; request?: PortalApi; scope?: () => unknown } = {},
) {
  const request = options.request ?? usePortalApi();
  const revision = ref(0);
  const result = shallowRef<ApiResult | null>(null);
  watch([path, revision, options.scope ?? (() => null)], ([url, , scope], old, onCleanup) => {
    const controller = new AbortController();
    let retry: ReturnType<typeof setTimeout>;
    onCleanup(() => {
      controller.abort();
      clearTimeout(retry);
    });
    if (url !== old?.[0] || scope !== old?.[2] || (result.value && result.value.status !== 200)) result.value = null;
    if (!url) return;
    const requestUrl = url;
    async function load() {
      try {
        const response = await request(requestUrl, { signal: controller.signal });
        if (controller.signal.aborted) return;
        result.value = response;
        if (options.retryUnavailable && response.status === 503) {
          retry = setTimeout(load, 1_000);
        }
      } catch (error) {
        if (!controller.signal.aborted) {
          const body = error instanceof PortalRequestError
            ? { title: error.title, detail: error.detail }
            : { title: "Unable to connect", detail: "Retry the request." };
          result.value = { status: 0, body, snapshot: null };
        }
      }
    }
    void load();
  }, { immediate: true });
  return { result, reload: () => { revision.value++; } };
}
