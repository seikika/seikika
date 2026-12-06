# How engineers evaluate connector listings

The earlier directory audit asked whether an operator could find and install a connector. GitHub earned full marks on that test. Its guide still made a reader infer what to do with the resulting data. This review follows the next task: choose a connector for a real work problem and inspect the product’s answer. It covers the eight first-party crates in the November 29 source tree. [Earlier audit](connector-directory.md)

## What to borrow from developer tools

We read primary listing pages and publisher guidance as an operator deciding whether to adopt an integration. For each, we looked for the first user-visible result, the evidence supporting it, and the path from discovery to a working setup. These observations concern the public pages. They do not measure conversion or product performance.

| Source | What the reader can inspect | Decision for Seikika |
|---|---|---|
| GitHub Marketplace | Its author guidance distinguishes the logo and feature card from screenshots of the installed product. | Give the upstream a recognizable identity in the directory and show the resulting portal view on the landing page. Use separate assets for those jobs. [Listing guidance](https://docs.github.com/en/apps/github-marketplace/listing-an-app-on-github-marketplace/writing-a-listing-description-for-your-app) |
| Backstage | The plugin directory shows the provider, category, mark and a short purpose before the reader follows the installation link. | Group cards by the work an operator is doing. With eight entries and one maintainer, category headings and site search suffice. [Plugin directory](https://backstage.io/plugins/) |
| Datadog | Its GitHub listing connects source-code access to concrete surfaces such as a snippet in a trace or a comment on a pull request. Permissions vary by feature. | Name the Seikika surface and the data needed to populate it. Distinguish optional capabilities, such as GitHub workflow statistics, from the basic repository read. [GitHub integration](https://docs.datadoghq.com/integrations/github/) |
| Fivetran | Its GitHub listing puts feature support, deployment models, schema diagram and table-specific limits within reach before setup. | Show record kinds and a readable flow diagram. Put conditionally required fields and defaults in a reference a reader can scan. [GitHub connector](https://fivetran.com/docs/connectors/applications/github) |
| Airbyte | Its GitHub source names sync modes, stream-specific limits and credentials. The separate Gen 2 listing identifies its experimental track. | Give sync and compatibility claims a precise scope. Seikika’s version, the upstream API, and the connector’s refresh modes answer different questions. [GitHub source](https://docs.airbyte.com/integrations/sources/github) · [Gen 2 source](https://docs.airbyte.com/integrations/sources/github-g2) |
| Port | The engineering intelligence guide connects source-control integrations to blueprints and the metrics those objects can support. | Trace an observation through the operator’s mapping to the user’s entity. For Git files, the descriptor claims an owner and the portal verifies it using a second source. [Engineering intelligence model](https://docs.port.io/guides/all/setup-engineering-intelligence-data-model/) |
| Stripe | Its checkout quickstart starts with a recognizable product outcome and gives the developer commands and a test environment. | Let readers inspect the result before obtaining a provider account. Ship a fixture replay for each story and keep the real authentication steps in its reference. [Checkout quickstart](https://docs.stripe.com/payments/quickstart) |

## Positioning and editorial decisions

**April Dunford’s positioning work.** A feature acquires value in a situation where someone has an alternative. For the Cloudflare listing the alternative is opening Workers deployment history to interpret a rollout. The distinct contribution is the join to the declared service environment. We kept the measurable 80/20 split and removed any need for a claim about minutes saved. [Dunford, *Obviously Awesome* and *Sales Pitch*](https://www.aprildunford.com/books)

**Jobs to Be Done.** The unit of the story is progress in a circumstance. The operator and the reader can have different jobs. For Runner, the operator chooses a suppression policy while the developer needs a line number and a command. For SCIM, the operator provisions identities while a team lead checks who still belongs to Checkout. [Christensen Institute, Jobs to Be Done](https://www.christenseninstitute.org/theory/jobs-to-be-done/)

**Geoffrey Moore’s whole product.** A pragmatic adopter needs the surrounding pieces that make the result possible. For Grafana this includes the data source, credentials, service name, dashboard UID and an environment declaration. The reference and reproducible kit make those dependencies visible. [Moore, *Crossing the Chasm*](https://geoffreyamoore.com/book/crossing-the-chasm/)

**Diátaxis.** A reader looking up the default run window and a reader deciding whether workflow evidence will help them have different needs. Give them stable destinations for evaluation, lookup and practice. [Diátaxis](https://diataxis.fr/)

## Review receipts

All eight use the same publication standard. Each row identifies the outcome inspected in the report generated by that connector’s example. The proof applies to Seikika 0.2.1 source and the included sample data. The record and configuration review used each crate’s runtime code, including conditional configuration in the Workspace and Runner parsers.

| Connector | Operator’s choice | Evidence the reader can reproduce |
|---|---|---|
| GitHub | Map protection and CODEOWNERS independently. | Checkout has a verified owner but fails Branch protected and remains bronze. [Walkthrough](../../npm/site/src/content/docs/connectors/github/example.md) |
| Git files | Read the Backstage descriptor and require authority for its owner claim. | Payments API shows a verified owner. Ledger has a conflicting claim in the same snapshot. [Walkthrough](../../npm/site/src/content/docs/connectors/git-files/example.md) |
| GitLab | Map numeric project identity, namespace and subgroup parents. | Project 71 points to the platform subgroup under payments. Its ancestry can be followed to acme. [Walkthrough](../../npm/site/src/content/docs/connectors/gitlab/example.md) |
| Workspace | Map broken Markdown links to the document scorecard. | The README names the missing runbook path. The overview document passes. [Walkthrough](../../npm/site/src/content/docs/connectors/workspace/example.md) |
| Runner | Score active Ruff results from SARIF. | The messy file has two findings, one active. Its check names the line-3 F401. The suppressed-only file is clean. [Walkthrough](../../npm/site/src/content/docs/connectors/runner/example.md) |
| SCIM | Map pushed group membership to portal identity. | Checkout’s members include bob and its parent is Payments. The portal attributes both fields to idp. [Walkthrough](../../npm/site/src/content/docs/connectors/scim/example.md) |
| Cloudflare Workers | Match the observed Worker to a production environment. | The recent deployments table distinguishes the previous 100% assignment from the subsequent 80/20 split. [Walkthrough](../../npm/site/src/content/docs/connectors/cloudflare/example.md) |
| Grafana | Match the telemetry identity and preserve instant query status. | The service card distinguishes 12.5 s, no data and 0 records at fixture time. The same replay later marks the observation stale. [Walkthrough](../../npm/site/src/content/docs/connectors/grafana/example.md) |

The outcome test uses the same CLI and offline report bundle a reader gets. The service example’s fixed observations mirror its integration kit. The capture script sets the browser clock to the observation time so the Grafana screenshot shows the values the user saw then. The walkthrough explains how to inspect the historical fields today. Catalog readers can enlarge each screenshot and use the diagram, field labels and captions as text.

## Breadth of use

The first edition led with a rollout on the directory and one screenshot on each overview. That let a demonstration stand in for the connector’s scope. We compared how established catalogs explain their breadth, then checked each candidate use against the source implementation or a consuming manifest.

| Market evidence | Design consequence |
|---|---|
| Backstage introduces catalog ownership and discovery as separate user needs. Port documents several scorecard decisions and illustrates each with a particular rule. [Backstage catalog](https://backstage.io/docs/features/software-catalog/) · [Port scorecard use cases](https://docs.port.io/governance/standards-and-compliance/examples/scorecard-use-cases/) | Name the decisions on the directory card. Use the overview for the actor, evidence and next action. A second screenshot of the same task adds no breadth. |
| Okta describes both user lifecycle and group provisioning. Grafana exposes dashboard lookup separately from data source queries. [Okta SCIM](https://developer.okta.com/docs/concepts/scim/) · [Grafana dashboard API](https://grafana.com/docs/grafana/latest/developer-resources/api-reference/http-api/dashboard/) | Check the independent operations already present. SCIM can support contact lookup and membership review. Grafana can resolve an environment’s dashboard even when a series returns no data. |
| Cloudflare separates deploy-time traffic allocation, rollback and scheduled invocations. A previous deployment can inform rollback planning, but both rollout inspection and rollback planning read the same history. Cron Triggers answer a separate operational question and have a script-scoped GET endpoint that accepts a Workers Metadata Read-Only token. [Deployments](https://developers.cloudflare.com/workers/versions-and-deployments/) · [Rollbacks](https://developers.cloudflare.com/workers/versions-and-deployments/rollbacks/) · [Cron Triggers](https://developers.cloudflare.com/workers/configuration/cron-triggers/) · [Schedules API](https://developers.cloudflare.com/api/resources/workers/subresources/scripts/subresources/schedules/methods/get/) | Add schedule inventory as an opt-in record kind with its own snapshot and refresh. Keep the previous deployment payload and default request behavior. Show the UTC schedule and observation time. Actual invocation success requires execution evidence. |

| Connector | Distinct decisions | Supporting evidence |
|---|---|---|
| GitHub | Route a branch-protection fix to its owner. Review an app’s installation scope. | [Protection, CODEOWNERS and installation mappings](../../examples/reference-portal/seikika.yaml) |
| Git files | Identify the team responsible for a catalog component. Find repositories that need onboarding documentation. | [Descriptor authority](../../examples/reference-portal/seikika.yaml) · [README presence mapping](../../examples/acme-live/seikika.yaml) |
| GitLab | Disambiguate a project by subgroup. Decide who qualifies for a release approval group. | [Project namespace](../../examples/nested-monorepo/.seikika/seikika.yaml) · [Approval tuples](../../examples/federated-actions/gitlab-org/seikika.yaml) |
| Workspace | Repair a broken relative link. Plan a dependency upgrade against declared and locked versions. | [Document checks](../../examples/repo-portal-starter) · [Dependency collector](../../crates/seikika-connector-workspace/src/main.rs) |
| Runner | Fix an active SARIF finding. Locate a Cargo member whose tests failed. | [SARIF fixtures](../../packages/sarif/tests) · [Per-crate jobs](../../.seikika/seikika.yaml) |
| SCIM | Look up a colleague’s provisioned contact details. Review team membership used by access policy. | [User and group fields](../../examples/reference-portal/seikika.yaml) · [Authorization model](../../examples/reference-portal/authz/model.fga) |
| Grafana | Triage collector lag. Check that the environment’s dashboard handoff resolves. | [Instant query samples](../../examples/service-catalog/fixtures/grafana.ndjson) · [Dashboard lookup and missing UID handling](../../crates/seikika-connector-grafana/src/main.rs) |
| Cloudflare Workers | Inspect version traffic during a release. Audit a scheduled job’s configured cadence. | [Independent records](../../examples/service-catalog/fixtures/cloudflare.ndjson) · [Schedules API emulator](../../examples/service-catalog/emulator.py) |

## Sources

- [Publishing standard](../design/connector-field-guides.md)
- [Connector implementation and supported inputs](../../crates/)
- [Service acceptance kit](../../scripts/service-catalog-acceptance.sh)
- [Report screenshot capture](../../npm/report-ui/scripts/connector-captures.mjs)
- [Devicon v2.17.0](https://github.com/devicons/devicon/tree/v2.17.0/icons) supplies the Git, GitHub, GitLab, Cloudflare and Grafana marks under its [MIT license](../../npm/site/public/connectors/marks/LICENSE-devicon.txt). Workspace, Runner and SCIM use original connector pictograms.
