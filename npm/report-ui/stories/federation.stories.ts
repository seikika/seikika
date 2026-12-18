// Federated entity pages (entity-pages.md §8.1): the same guide page read from each level of
// federation, built by the core's federated view builder from the `examples/enterprise-federation`
// scenarios. `fixtures/federation-pages.json` is written by `cargo test -p seikika-api --test
// federated_pages`. The probe checks what each level must tell its reader.
import pages from "../fixtures/federation-pages.json";
import { h } from "vue";
import type { ReportData } from "../src/types";
import FederationGallery from "./FederationGallery.vue";
import { publications } from "./publication-fixture";
import { component, fixture, page } from "./report";

const reports = pages as unknown as Record<string, Record<string, ReportData>>;
const report = (scenario: string, portal: string) => fixture(reports[scenario][portal]);
const entity = (id: string) => "entity/" + encodeURIComponent(id);

export default { title: "Pages/Federation" };

/** Level 1: a leaf portal that includes other teams' extensions, in the order it chose. */
export const LeafPortal = page(report("acquisition", "commerce"), entity("service:acme/commerce/checkout-web"));
/** Level 2: the CI platform's own portal puts its namespace first. */
export const HorizontalPortal = page(report("acquisition", "ci-platform"), entity("service:acme/commerce/checkout-web"));
/** Level 3: the CTO office's parent view: who reports it, and whether they agree. */
export const ParentView = page(report("acquisition", "enterprise"), entity("service:acme/commerce/checkout-web"));
/** Level 4: Kumo's Workload under the CTO office's Service term. */
export const AliasedKind = page(report("acquisition", "enterprise"), entity("workload:dashboard"));
/** Level 4: two teams' Components share an id, and nobody has said whether they are the same. */
export const DistinctTerms = page(report("monorepo-components", "company"), entity("@web/ui-kit/component:button"));
/** Level 4: the same parent view for a viewer who may not see the design-system portal. */
export const RestrictedViewer = page(report("acquisition", "enterprise-without-design-system"), entity("service:acme/commerce/checkout-web"));
/** Every page of every scenario, for the exit check: each renders, with no block error. */
export const EveryPage = component(() => h(FederationGallery, { reports }));

const directory = fixture(publications);
const pair = "overview?view=practices&left=child%3A%5B%22garden%22%5D&right=child%3A%5B%22harbor%22%5D";
/** @pageId federation.guide */
export const SharedTerm = page(directory,"overview?view=guide&group=Service&filter=tools&focus=go+test");
export const Sources = page(directory,"overview?view=sources");
export const Source = page(directory,"overview?source=child%3A%5B%22garden%22%5D");
export const Practices = page(directory,"overview?view=practices");
export const ComparedSources = page(directory,pair);
export const ComparedEvidence = page(directory,pair+"&card=%40garden%2Finstructions&rule=documented");
export const MissingSource = page(directory,"overview?view=practices&left=local&right=gone");
