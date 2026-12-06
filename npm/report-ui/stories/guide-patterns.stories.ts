import { h } from "vue";
// The style guide: Patterns. Each page is a Vue component in stories/guide/pages.
import PatternStandardsPage from "./guide/pages/PatternStandards.vue";
import PatternFilteringPage from "./guide/pages/PatternFiltering.vue";
import PatternStatesPage from "./guide/pages/PatternStates.vue";
import PatternExploringPage from "./guide/pages/PatternExploring.vue";
import PatternCollectionsPage from "./guide/pages/PatternCollections.vue";

export default { title: "Design system/Patterns", parameters: { layout: "fullscreen" } };

const page = (component: object, name: string) => ({ name, render: () => ({ setup: () => () => h(component) }) });

export const StandardsAndMetaStandards = page(PatternStandardsPage, "Standards and meta-standards");
export const Collections = page(PatternCollectionsPage, "Collections");
export const Filtering = page(PatternFilteringPage, "Filtering");
export const EmptyLoadingAndError = page(PatternStatesPage, "Empty, loading and error");
export const ExploringAFederation = page(PatternExploringPage, "Exploring a federation");
