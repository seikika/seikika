import { h } from "vue";
// The style guide: Components. Each page is a Vue component in stories/guide/pages.
import ActionsPage from "./guide/pages/Actions.vue";
import BadgesPage from "./guide/pages/Badges.vue";
import FeedbackPage from "./guide/pages/Feedback.vue";
import StatTilesPage from "./guide/pages/StatTiles.vue";
import OverlaysPage from "./guide/pages/Overlays.vue";
import NavigationPage from "./guide/pages/Navigation.vue";
import ExplainersPage from "./guide/pages/ExplainerPictures.vue";
import FieldsPage from "./guide/pages/Fields.vue";

export default { title: "Design system/Components", parameters: { layout: "fullscreen" } };

const page = (component: object, name: string) => ({ name, render: () => ({ setup: () => () => h(component) }) });

export const Actions = page(ActionsPage, "Actions");
export const BadgesAndMarks = page(BadgesPage, "Badges and marks");
export const Feedback = page(FeedbackPage, "Feedback");
export const StatTiles = page(StatTilesPage, "Stat tiles");
export const Overlays = page(OverlaysPage, "Overlays");
export const Navigation = page(NavigationPage, "Navigation");
export const Fields = page(FieldsPage, "Fields");
export const Explainers = page(ExplainersPage, "Explainers");
