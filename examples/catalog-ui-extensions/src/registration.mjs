import { reactComponent, svelteComponent, vueComponent } from "./adapters.mjs";
import ReleaseTime from "./ReleaseTime.jsx";
import ReviewTime from "./ReviewTime.svelte";
import ObservedTime from "./ObservedTime.vue";
import ReactGrid from "./CatalogGrid.jsx";
import SvelteGrid from "./CatalogGrid.svelte";
import VueGrid from "./CatalogGrid.vue";
import PermissionList from "./PermissionList.jsx";
import AppPage from "./AppPage.vue";
import timeCss from "./release-time.css?inline";
import gridCss from "./grid.css?inline";
import permissionCss from "./permission-list.css?inline";
import pageCss from "./app-page.css?inline";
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

// Version 2: a block the GitHubApp page spec places as `example/permission-list`, and the page
// that arranges the GitHubApp sections. Each declares the kind it was written for.
function styled(render, css) {
  return (element, props, signal) => {
    adoptStyles(element, css);
    render(element, props, signal);
  };
}

// Asks the portal who reads, and is there for one of them. A report file has no portal to ask.
function readerNote(element, { params, fetch, hide }, signal) {
  if (!fetch) return false;
  element.textContent = "Looking you up";
  fetch("/v1/me", { signal }).then(async answer => {
    const { user } = await answer.json();
    if (!answer.ok || user !== params.reader) return hide();
    element.textContent = params.text;
  }).catch(() => hide());
}

export default [
  dateField("example/release-time", "releasedAt", reactComponent(ReleaseTime), timeCss),
  dateField("example/review-time", "nextReviewAt", svelteComponent(ReviewTime)),
  dateField("example/observed-time", "observedAt", vueComponent(ObservedTime)),
  grid("example/catalog-grid", "Repository", svelteComponent(SvelteGrid)),
  grid("example/group-grid", "Group", reactComponent(ReactGrid)),
  grid("example/user-grid", "User", vueComponent(VueGrid)),
  {
    apiVersion: 2, id: "example/permission-list", target: "block", kind: "GitHubApp", requires: ["fields.permissions"],
    mount: styled(reactComponent(PermissionList), permissionCss),
  },
  { apiVersion: 2, id: "example/reader-note", target: "block", kind: "GitHubApp", mount: readerNote },
  { apiVersion: 2, id: "example/app-page", target: "page", kind: "GitHubApp", mount: styled(vueComponent(AppPage), pageCss) },
];
