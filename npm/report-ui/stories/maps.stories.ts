import openfgaJson from "../fixtures/openfga.json";
import { fixture, page } from "./report";
import type { ReportData } from "../src/types";

export default { title: "Pages/Catalog maps" };

// A projection of examples/reference-portal/seikika.yaml and its github.ndjson
// installation 4412. The declaration stays independent of the observed targets.
const installation = "installation:4412";
const repositories = ["repository:payments-api", "repository:checkout-web"];
const reference: ReportData = {
  portal: "Reference Portal",
  catalog: { GitHubAppInstallation: [installation], Repository: repositories },
  kinds: {
    GitHubAppInstallation: {
      fields: { app: { type: "string" }, selection: { type: "enum", values: ["all", "selected"] } },
      relations: { installedOn: { to: "Repository", many: true } },
    },
    Repository: { fields: { title: { type: "string" } } },
  },
  scorecards: {},
  scores: {},
  entities: {
    [installation]: {
      fields: { app: "renovate", selection: "selected" },
      relations: { in: [], out: repositories.map(to => ({ relation: "installedOn", to })) },
    },
    ...Object.fromEntries(repositories.map(id => [id, {
      fields: { title: id.slice("repository:".length) },
      relations: { in: [{ relation: "installedOn", from: installation }], out: [] },
    }])),
  },
};

const openfga = fixture(openfgaJson);
const workflow = "workflow:.github/workflows/claude-code-review.yaml";
const action = "action:auth0/auth0-ai-pr-analyzer-gh-action";

export const InstallationSchema = page(reference, "catalog/GitHubAppInstallation?view=map");
export const WorkflowRelationships = page(openfga, "entity/" + encodeURIComponent(workflow) + "?view=map");
export const ActionRelationships = page(openfga, "entity/" + encodeURIComponent(action) + "?view=map");
