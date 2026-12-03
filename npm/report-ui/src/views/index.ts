import type { Component } from "vue";
import type { Route } from "../lib/routes";
import RuleView from "./RuleView.vue";

/**
 * The report's pages on Vue components, by route mode. Each takes `data`, `summary`, `route` and,
 * for a filtered catalog, `catalogIds`. Modes not listed still come from `buildView`.
 */
export const VIEW_COMPONENTS: Partial<Record<Route["mode"], Component>> = {
  rule: RuleView,
};
