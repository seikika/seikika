import starterMetaJson from "../fixtures/starter-meta.json";
import { fixture, page, routes } from "./report";

// The repo portal starter with a third scorecard and the meta-scoring package at its defaults: a
// first adoption, where 17 meta-standards sit beside 3 standards (scripts/fixtures/starter-meta.yaml).
const data = fixture(starterMetaJson);

const r = routes(data, { kind: "Doc", scorecard: "doc-titles", entity: "doc:README.md" });

export default { title: "Pages/Starter with meta-scoring" };

export const Overview = page(data, r.overview);
export const Catalog = page(data, r.catalog);
export const CatalogKind = page(data, r.catalogKind);
export const CatalogKindCards = page(data, r.catalogKind + "?view=cards");
export const Entity = page(data, r.entity);
export const Scorecards = page(data, r.scorecards);
export const Scorecard = page(data, r.scorecard);
export const MetaHealth = page(data, "meta");
export const MetaCatalog = page(data, "catalog?role=meta");
export const MetaScorecards = page(data, "scorecards?role=meta");
export const MetaScorecard = page(data, "scorecard/meta-rule");
export const ScorecardEntity = page(data, "entity/" + encodeURIComponent("scorecard:repo/doc-titles"));
export const RuleEntityList = page(data, "catalog/Rule?role=meta");
export const RuleEntity = page(data, "entity/" + encodeURIComponent("rule:repo/doc-titles/has-title"));
// A level bar's link: the kind's list at one lowest level, as a removable filter condition.
export const CatalogKindAtLevel = page(data, r.catalogKind + "?level=bronze");
export const CatalogKindCardsAtLevel = page(data, r.catalogKind + "?view=cards&level=bronze");
