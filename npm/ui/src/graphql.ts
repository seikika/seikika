import type { ApiResult, PortalApi } from "./api";
import { usePortalApi, usePortalRequest } from "./requests";

// Only names from the server's operation registry go over the wire.
const roots = {
  EntityTools: "entity", PortalHome: "home", PortalOperations: "operations",
  PortalStatus: "portalStatus", PortalUnread: "unread", Ownership: "explain", EntityHistory: "entityHistory",
  ScorecardHistory: "scorecardHistory", CampaignHistory: "campaignHistory",
  Radar: "entities", Search: "entities",
} as const;

type Query = [keyof typeof roots, Record<string, unknown>?];

export async function portalQuery(api: PortalApi, [operationName, variables = {}]: Query, init?: RequestInit): Promise<ApiResult> {
  const response = await api("/v1/graphql", {
    ...init, method: "POST", body: JSON.stringify({ operationName, variables }),
  });
  if (response.status !== 200) return response;
  const body = response.body?.data?.[roots[operationName]];
  if (response.body?.errors?.length || body === undefined) {
    return { ...response, status: 502, body: { title: "Unable to load portal data" } };
  }
  return { ...response, status: body === null ? 404 : 200, body };
}

export function usePortalQuery(query: () => Query | null, options: {
  retryUnavailable?: boolean;
  scope?: () => unknown;
} = {}) {
  const api = usePortalApi();
  // The hook keys cancellation and retries on a stable string, including variables.
  return usePortalRequest(() => {
    const selection = query();
    return selection && JSON.stringify(selection);
  }, {
    ...options,
    request: (key, init) => portalQuery(api, JSON.parse(key), init),
  });
}
