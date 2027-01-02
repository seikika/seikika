import snapshot from "../fixtures/s4s.json";
import assessments from "../fixtures/s4s-assessments.json";
import { createApp } from "vue";
import type { CatalogExtension } from "../src/extensions/contract";
import CratePage from "./ejected/CratePage.vue";
import { fixture, page, routes } from "./report";

const s4s = fixture(snapshot);

const r = routes(s4s, { track: "delivery", kind: "Crate", entity: "crate:seikika-cli", scorecard: "maintainer-skill", rule: "has-example", compare: "vs-backstage-capabilities" });

export default { title: "Pages/Seikika for Seikika" };

export const Overview = page(s4s, r.overview);
/** @pageId overview.guide */
export const SoftwareGuide = page(s4s, "overview?view=guide");
export const SecurityQuality = page(s4s, "scorecard/maintainer-ci-security?panel=quality");
export const QualityOfStandards = page(s4s, "overview?view=standards");
export const RuleQuality = page(s4s, "overview?view=standards&entity=rule%3Aseikika%2Fmaintainer-docs%2Fcites-sources");
export const ActionDefinitions = page(s4s, "actions");
export const CheckMap = page(s4s, "overview?view=outcomes");
export const CheckEvidence = page(s4s, "overview?view=outcomes&card=maintainer-decision-coverage&outcome=fail&page=2");
export const Tracks = page(s4s, r.tracks);
export const Track = page(s4s, r.track);
export const Catalog = page(s4s, r.catalog);
export const CatalogKind = page(s4s, r.catalogKind);
export const Entity = page(s4s, r.entity);
// The measured page has no name long enough to push a phone's edge; this portal's own API crate does.
const longNameView = structuredClone(s4s.views!["crate:seikika-cli"]);
const hotspots = longNameView.blocks!["hotspots/1"] as { params: { rows: { text: string }[][] } };
hotspots.params.rows[0][0].text = "AppState::recompute_and_publish_without_waiting";
export const EntityLongNames = page({
  ...s4s,
  views: { ...s4s.views, "crate:seikika-cli": longNameView },
}, r.entity);
// The measured catalog stays intact. The synthetic OTLP scope exercises late-page access at scale.
const scope = "scope-spans:telemetry";
const spans = Array.from({ length: 2048 }, (_, index) => `span:${String(index + 1).padStart(4, "0")}`);
const relationshipReport = fixture({
  ...s4s,
  catalog: { ...s4s.catalog, ScopeSpans: [scope], Span: spans },
  kinds: {
    ...s4s.kinds,
    Field: { ...s4s.kinds?.Field, relations: { fieldOf: { to: "Kind", many: false } } },
    Doc: { ...s4s.kinds?.Doc, relations: { mentionsCommand: { to: "Command", many: true } } },
    ScopeSpans: { title: "Scope spans", relations: { spans: { to: "Span", many: true } } },
    Span: { display: { groupBy: "batch" } },
  },
  entities: {
    ...s4s.entities,
    [scope]: { fields: { name: "Synthetic OTLP scope" }, relations: { in: [], out: spans.map(to => ({ relation: "spans", to })) } },
    ...Object.fromEntries(spans.map((id, index) => [id, {
      fields: { name: `Span ${id.slice(5)}`, batch: `Batch ${Math.floor(index / 512) + 1}` },
      relations: { in: [{ relation: "spans", from: scope }], out: [] },
    }])),
  },
  entityOverview: {
    ...s4s.entityOverview,
    ...Object.fromEntries(spans.map(id => [id, { name: `Span ${id.slice(5)}` }])),
  },
});
export const EntityRelationships = page(relationshipReport, "entity/" + encodeURIComponent("kind:seikika/Product"));
// The same crate under each template that ships (entity-pages.md §4): `improve` puts what to do
// next first, `map` where it sits among other entities. The probe checks each journey section.
const withTemplate = (name: string) => fixture({
  ...s4s, kinds: { ...s4s.kinds, Crate: { ...s4s.kinds?.Crate, page: s4s.pageTemplates?.[name] } },
});
export const EntityImprove = page(withTemplate("improve"), r.entity);
export const EntityMap = page(withTemplate("map"), r.entity);
// The Crate page as `seikika display eject Crate` writes it, mounted as a version 2 page: one
// native slot per section, which the host fills. The probe checks each section lands in its slot.
const ejected: CatalogExtension = {
  apiVersion: 2, id: "story/crate-page", target: "page", kind: "Crate",
  mount(element, props, signal) {
    const app = createApp(CratePage, { ...props });
    signal.addEventListener("abort", () => app.unmount(), { once: true });
    app.mount(element);
  },
};
export const EntityEjected = page(s4s, r.entity, [ejected]);
// The work's languages: their list counts only the standards' levels, and the Rust page names
// each extension's facts in its owner's words. The probe checks both.
export const Languages = page(s4s, "catalog/Language");
export const LanguageRust = page(s4s, "entity/" + encodeURIComponent("language:rust"));
export const Campaigns = page(s4s, r.campaigns);
export const Campaign = page(s4s, r.campaign);
export const Scorecards = page(s4s, r.scorecards);
export const Scorecard = page(s4s, r.scorecard);
export const Rule = page(s4s, r.rule);
export const Compare = page(s4s, r.compare);
export const CompareFactor = page(s4s, r.compareFactor);
export const NotFound = page(s4s, r.notFound);

const assessmentData = fixture(assessments);
const scoredCard = "scorecard:seikika/maintainer-skill";
const exampleCard = "scorecard:example/maintainer-skill";
export const MetaCatalog = page({
  ...s4s,
  catalog: { ...s4s.catalog, Scorecard: [exampleCard, ...s4s.catalog.Scorecard], Assessment: assessmentData.catalog.Assessment },
  rubrics: assessmentData.rubrics,
  entities: {
    ...assessmentData.entities,
    [scoredCard]: {
      fields: { catalogFact: "Skill scorecard catalog field" },
      relations: { in: [{ relation: "ruleOf", from: "rule:seikika/maintainer-skill/has-example" }], out: [] },
    },
    [exampleCard]: { fields: { catalogFact: "Example portal catalog field" } },
  },
  actions: ["First action", "Review skill"].map(name => ({ name, kind: "Scorecard", entities: [scoredCard], executor: "command" })),
}, "catalog");

// Standards and meta-standards have separate indexes; this is the operators' one.
export const MetaStandards = page(s4s, "scorecards?role=meta");

// The meta-standards side of the rail: health first, then each list of the portal's own model.
export const MetaHealth = page(s4s, "meta");
export const MetaKinds = page(s4s, "catalog?role=meta");
export const MetaTracks = page(s4s, "tracks?role=meta");
export const MetaCampaigns = page(s4s, "campaigns?role=meta");

// Every list page draws as cards or as the grid; these pin the grid.
export const TracksGrid = page(s4s, "tracks?view=grid");
export const CampaignsGrid = page(s4s, "campaigns?view=grid");
export const CatalogGrid = page(s4s, "catalog?view=grid");
export const ScorecardsGrid = page(s4s, "scorecards?view=grid");
// A kind's own page as the grid: its scorecards, then the facts its display features.
export const CatalogKindGrid = page(s4s, "catalog/Crate?view=grid");

// The explorer opens in a side sheet over the page it was opened from.
export const ExplorerOpen = {
  ...page(s4s, r.catalogKind),
  play: async ({ canvasElement }: { canvasElement: HTMLElement }) => {
    const button = [...canvasElement.querySelectorAll<HTMLButtonElement>("button")].find(b => /^Explore catalog/.test(b.textContent?.trim() ?? ""));
    button?.click();
  },
};
