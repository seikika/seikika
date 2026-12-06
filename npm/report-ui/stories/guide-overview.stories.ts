import { h } from "vue";
// The style guide: Overview. Each page is a Vue component in stories/guide/pages.
import IntroductionPage from "./guide/pages/Introduction.vue";
import PersonasPage from "./guide/pages/Personas.vue";
import VoicePage from "./guide/pages/Voice.vue";
import AccessibilityPage from "./guide/pages/Accessibility.vue";

export default { title: "Design system/Overview", parameters: { layout: "fullscreen" } };

const page = (component: object, name: string) => ({ name, render: () => ({ setup: () => () => h(component) }) });

export const Introduction = page(IntroductionPage, "Introduction");
export const Personas = page(PersonasPage, "Personas");
export const VoiceAndContent = page(VoicePage, "Voice and content");
export const Accessibility = page(AccessibilityPage, "Accessibility");
