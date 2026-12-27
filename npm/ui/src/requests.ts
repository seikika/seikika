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
  options: {
    retryUnavailable?: boolean;
    revalidate?: boolean;
    retainOnUnavailable?: (response: ApiResult) => boolean;
    request?: PortalApi;
    scope?: () => unknown;
  } = {},
) {
  const request = options.request ?? usePortalApi();
  const revision = ref(0);
  const result = shallowRef<ApiResult | null>(null);
  const loading = ref(false);
  const unavailable = ref(false);
  watch([path, revision, options.scope ?? (() => null)], ([url, , scope], old, onCleanup) => {
    const controller = new AbortController();
    let retry: ReturnType<typeof setTimeout>;
    onCleanup(() => {
      controller.abort();
      clearTimeout(retry);
    });
    loading.value = false;
    if (url !== old?.[0] || scope !== old?.[2] || (result.value && result.value.status !== 200)) {
      result.value = null;
      unavailable.value = false;
    }
    if (!url) return;
    const requestUrl = url;
    let retryDelay = 1_000;
    async function load() {
      const cached = options.revalidate && result.value?.status === 200 ? result.value : null;
      const retain = cached != null && options.retainOnUnavailable?.(cached) === true;
      loading.value = true;
      try {
        const response = await request(requestUrl, {
          signal: controller.signal,
          headers: cached?.etag ? { "If-None-Match": cached.etag } : undefined,
        });
        if (controller.signal.aborted) return;
        unavailable.value = retain && [502, 503, 504].includes(response.status);
        if (!(cached?.etag && response.status === 304) && !unavailable.value) result.value = response;
        // A portal that has just started has nothing yet, and its reader should not have to ask again.
        if ((options.retryUnavailable || response.body?.title === "starting") && response.status === 503 && !retain) {
          retry = setTimeout(load, retryDelay);
          retryDelay = Math.min(retryDelay * 2, 30_000);
        }
      } catch (error) {
        if (!controller.signal.aborted) {
          unavailable.value = retain;
          if (retain) return;
          const body = error instanceof PortalRequestError
            ? { title: error.title, detail: error.detail }
            : { title: "Unable to connect", detail: "Retry the request." };
          result.value = { status: 0, body, snapshot: null };
        }
      } finally {
        if (!controller.signal.aborted) loading.value = false;
      }
    }
    void load();
  }, { immediate: true });
  return { result, loading, unavailable, reload: () => { revision.value++; } };
}
