import { targetKinds } from "./scorecard-target";
import { computed, type ComputedRef } from "vue";
import { idsOnSide } from "./roles";
import { catalogSide, useWorkspace } from "./workspace";
import { kindGroupsOf, unusedMetaKinds } from "./kinds";
import { scoredKinds } from "./summary";
import type { CatalogReport } from "../types";

type Side = "standard" | "meta" | undefined;

/**
 * The catalog's kind groups on one side (the work's kinds, or the portal's own model), with what the
 * kind cards need: which kinds a scorecard rates or compares, and how many kinds sit on the other side.
 */
export function useCatalogSide(data: () => CatalogReport, side: () => Side) {
  const workspace = useWorkspace();
  const allGroups = computed(() => kindGroupsOf(data()));
  const onSide = (k: string) => !side() || catalogSide(k, data().kinds, workspace()) === side();
  const groups = computed(() => {
    const listed = allGroups.value.map(g => {
      const kinds = g.kinds.filter(onSide);
      return { ...g, kinds, count: kinds.reduce((n, k) => n + idsOnSide(data(), k, side()).length, 0) };
    }).filter(g => g.kinds.length);
    // The meta-catalog lists every kind of the platform, so an operator can find each tool before using it.
    const unused = side() === "meta" ? unusedMetaKinds(data()) : [];
    return unused.length ? [...listed, { name: "__unused", title: "Not used yet", kinds: unused, count: 0 }] : listed;
  });
  const kindTotal = computed(() => allGroups.value.reduce((n, g) => n + g.kinds.length, 0));
  const sideKinds = computed(() => groups.value.reduce((n, g) => n + g.kinds.length, 0));
  const sideEntities = computed(() => groups.value.reduce((n, g) => n + (g.count || 0), 0));
  const scored: ComputedRef<Record<string, boolean>> = computed(() => scoredKinds(data()));
  const compared = computed(() => {
    const out: Record<string, boolean> = {};
    for (const n of Object.keys(data().comparisons || {})) {
      for (const kind of targetKinds(data().scorecards?.[n])) out[kind] = true;
    }
    return out;
  });
  return { groups, kindTotal, sideKinds, sideEntities, scored, compared };
}
