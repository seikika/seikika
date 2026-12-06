import { computed, type ComputedRef } from "vue";
import { kindRole } from "@seikika/ui/standard-role";
import { idsOnSide, sideOf } from "./roles";
import { kindGroupsOf } from "./kinds";
import { scoredKinds } from "./summary";
import type { CatalogReport } from "../types";

type Side = "standard" | "meta" | undefined;

/**
 * The catalog's kind groups on one side (the work's kinds, or the portal's own model), with what the
 * kind cards need: which kinds a scorecard rates or compares, and how many kinds sit on the other side.
 */
export function useCatalogSide(data: () => CatalogReport, side: () => Side) {
  const allGroups = computed(() => kindGroupsOf(data()));
  const onSide = (k: string) => !side() || sideOf(kindRole(k, data().kinds)) === side();
  const groups = computed(() => allGroups.value.map(g => {
    const kinds = g.kinds.filter(onSide);
    return { ...g, kinds, count: kinds.reduce((n, k) => n + idsOnSide(data(), k, side()).length, 0) };
  }).filter(g => g.kinds.length));
  const kindTotal = computed(() => allGroups.value.reduce((n, g) => n + g.kinds.length, 0));
  const sideKinds = computed(() => groups.value.reduce((n, g) => n + g.kinds.length, 0));
  const sideEntities = computed(() => groups.value.reduce((n, g) => n + (g.count || 0), 0));
  const scored: ComputedRef<Record<string, boolean>> = computed(() => scoredKinds(data()));
  const compared = computed(() => {
    const out: Record<string, boolean> = {};
    for (const n of Object.keys(data().comparisons || {})) {
      const k = (data().scorecards?.[n] || {}).kind;
      if (k) out[k] = true;
    }
    return out;
  });
  return { groups, kindTotal, sideKinds, sideEntities, scored, compared };
}
