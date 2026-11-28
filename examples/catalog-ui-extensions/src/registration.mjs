import { reactComponent, svelteComponent, vueComponent } from "./adapters.mjs";
import ReleaseTime from "./ReleaseTime.jsx";
import ReviewTime from "./ReviewTime.svelte";
import ObservedTime from "./ObservedTime.vue";
import ReactGrid from "./CatalogGrid.jsx";
import SvelteGrid from "./CatalogGrid.svelte";
import VueGrid from "./CatalogGrid.vue";
import timeCss from "./release-time.css?inline";
import gridCss from "./grid.css?inline";
import { formatInstant } from "./datetime.mjs";

function adoptStyles(element, css) {
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(css);
  element.getRootNode().adoptedStyleSheets = [sheet];
}

function dateField(id, field, render, css) {
  return {
    apiVersion: 1, id, target: "field", kind: "Repository", field,
    mount(element, props, signal) {
      const stamp = formatInstant(props);
      if (!stamp) return false;
      if (css) adoptStyles(element, css);
      render(element, stamp, signal);
    },
  };
}

function grid(id, kind, render) {
  return {
    apiVersion: 1, id, kind, target: "layout",
    mount(element, _props, signal) {
      adoptStyles(element, gridCss);
      render(element, {}, signal);
    },
  };
}

export default [
  dateField("example/release-time", "releasedAt", reactComponent(ReleaseTime), timeCss),
  dateField("example/review-time", "nextReviewAt", svelteComponent(ReviewTime)),
  dateField("example/observed-time", "observedAt", vueComponent(ObservedTime)),
  grid("example/catalog-grid", "Repository", svelteComponent(SvelteGrid)),
  grid("example/group-grid", "Group", reactComponent(ReactGrid)),
  grid("example/user-grid", "User", vueComponent(VueGrid)),
];
