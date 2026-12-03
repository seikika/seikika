import { h } from "vue";
// The style guide: Brand. Each page is a Vue component in stories/guide/pages.
import LogoPage from "./guide/pages/Logo.vue";
import BrandInUsePage from "./guide/pages/BrandInUse.vue";

export default { title: "Design system/Brand", parameters: { layout: "fullscreen" } };

const page = (component: object, name: string) => ({ name, render: () => ({ setup: () => () => h(component) }) });

export const Logo = page(LogoPage, "Logo and mark");
export const BrandInUse = page(BrandInUsePage, "Brand in use");
