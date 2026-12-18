import { inject, provide, ref, toRaw, watch, type InjectionKey, type Ref } from "vue";
import { parseHash, pinnedFindingView } from "./routes";
import type { ReportData } from "../types";

type Identity = string | undefined;
const key: InjectionKey<Ref<Identity>> = Symbol("report-data-digest");
const fingerprints = new WeakMap<ReportData,Promise<string>>();

/** SHA-256 of the complete input's JSON serialization, including property
 * order. This distinguishes data editions. It cannot authenticate a publisher
 * or identify a source commit. Only static, non-personal reports qualify. */
export async function fingerprint(input: ReportData) {
  if (!globalThis.crypto?.subtle || input.viewer || input.viewerMethod || input.publicCatalog) return "";
  try {
    const bytes = new TextEncoder().encode(JSON.stringify(input));
    const hash = await globalThis.crypto.subtle.digest("SHA-256",bytes);
    return Array.from(new Uint8Array(hash), b => b.toString(16).padStart(2,"0")).join("");
  } catch { return ""; }
}

export function provideIdentity(source: () => ReportData | undefined) {
  const identity = ref<Identity>("");
  provide(key,identity);
  watch(source,(value,_,onCleanup) => {
    identity.value = value ? undefined : "";
    if (!value) return;
    const data = toRaw(value);
    let current = true;
    // Yield the initial render. Scope switches reuse the full edition.
    const handle = setTimeout(async () => {
      if (!fingerprints.has(data)) fingerprints.set(data,fingerprint(data));
      const digest = await fingerprints.get(data);
      if (current) identity.value = digest;
    },0);
    onCleanup(() => { current = false; clearTimeout(handle); });
  },{immediate:true,flush:"sync"});
}

export const useIdentity = () => inject(key,ref<Identity>(""));

/** Apply the same policy to the global Share control and an item's shortcut.
 * Preserve incoming pins even if they mismatch the open file. */
export function findingLink(route: string, digest: Identity) {
  const { mode, query } = parseHash(route);
  if (mode !== "overview" || query?.view !== "outcomes" ||
      !query.card || !query.rule || !query.outcome || !query.entity) return;
  // Legacy readers understand "outcomes" but ignore edition. Give pinned
  // findings a distinct selector so rollback cannot silently show a new result.
  const params = new URLSearchParams(route.slice(route.indexOf("?")+1));
  params.set("view",pinnedFindingView);
  const edition = query.edition ?? (digest || undefined);
  if (edition !== undefined) {
    params.set("edition",edition);
    return { route:"overview?" + params, state:matchEdition(edition,digest) };
  }
  return {route,state:digest === undefined ? "pending" : "unbound"};
}

export function matchEdition(requested: string | undefined, current: Identity) {
  if (requested === undefined) return "unbound";
  if (current === undefined) return "pending";
  if (!current) return "unavailable";
  return requested === current ? "match" : "different";
}
