import type { Component } from "vue";
import type { Route } from "../lib/routes";
import CampaignView from "./CampaignView.vue";
import CampaignsView from "./CampaignsView.vue";
import CatalogView from "./CatalogView.vue";
import CompareView from "./CompareView.vue";
import EntityView from "./EntityView.vue";
import MetaHealthView from "./MetaHealthView.vue";
import RuleView from "./RuleView.vue";
import ScorecardIndexView from "./ScorecardIndexView.vue";
import ScorecardView from "./ScorecardView.vue";
import TracksView from "./TracksView.vue";

/**
 * The report's pages on Vue components, by route mode. Each takes `data`, `summary`, `route` and,
 * for a filtered catalog, `catalogIds`. Modes not listed still come from `buildView`.
 */
export const VIEW_COMPONENTS: Partial<Record<Route["mode"], Component>> = {
  catalog: CatalogView,
  rule: RuleView,
  compare: CompareView,
  tracks: TracksView,
  campaigns: CampaignsView,
  campaign: CampaignView,
  entity: EntityView,
  meta: MetaHealthView,
  scorecards: ScorecardIndexView,
  scorecard: ScorecardView,
};
