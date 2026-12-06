import { h } from "vue";
// The style guide: Foundations. Each page is a Vue component in stories/guide/pages.
import ColorPage from "./guide/pages/Color.vue";
import TypographyPage from "./guide/pages/Typography.vue";
import LayoutPage from "./guide/pages/Layout.vue";
import ShapePage from "./guide/pages/Shape.vue";
import MotionPage from "./guide/pages/Motion.vue";
import IconographyPage from "./guide/pages/Iconography.vue";
import DataVizPage from "./guide/pages/DataViz.vue";

export default { title: "Design system/Foundations", parameters: { layout: "fullscreen" } };

const page = (component: object, name: string) => ({ name, render: () => ({ setup: () => () => h(component) }) });

export const Color = page(ColorPage, "Color");
export const Typography = page(TypographyPage, "Typography");
export const SpacingAndLayout = page(LayoutPage, "Spacing and layout");
export const ShapeAndElevation = page(ShapePage, "Shape and elevation");
export const Motion = page(MotionPage, "Motion");
export const Iconography = page(IconographyPage, "Iconography");
export const DataVisualization = page(DataVizPage, "Data visualization");
