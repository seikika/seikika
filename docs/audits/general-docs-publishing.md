# General documentation publishing audit

At revision `0c679d18`, Seikika had 63 public documentation pages outside the connector and standards-package directories. A page could pass the existing site scorecard while linking to a retired source directory. An operator could also read that report composition was planned while using it in the public demo.

## What generalizes from the marketplaces

| Source | Publishing choice | Application in Seikika |
|---|---|---|
| April Dunford’s *Obviously Awesome* | Position a capability against the alternative a reader actually uses. | Seven comparison pages now propose a small pilot alongside the existing Backstage pilot. The results belong to the evaluating team. [Positioning and meaningful differences](https://www.aprildunford.com/books) |
| Diátaxis | Learning a skill, doing a task, looking up a contract and understanding a model require different forms of evidence. | A tutorial pairs an action with its result. A reference identifies the contract. A concept traces a concrete input to its consequence. [Documentation framework](https://diataxis.fr/) |
| React and Google developer documentation | Give readers a way to exercise the behavior and recognize the consequence of a step. | The quickstart shows the observed failing CLI output. The portal walkthrough pairs the rule with a screenshot from the same fixture. [React documentation redesign](https://react.dev/blog/2023/03/16/introducing-react-dev) · [Writing procedures](https://developers.google.com/style/procedures) |
| W3C Web Accessibility Initiative | Use meaningful headings, link text and image alternatives so readers can find information in different ways. | The catalog diagram is an ordered list in reading order. The portal’s branch protection finding is also available in text. [Writing for web accessibility](https://www.w3.org/WAI/tips/writing/) |

## Page-by-page review

Compared each published page with the criteria for its reader’s job. **Revised** identifies an edit in this change. **Retained** identifies an existing passage or interface that already gives the reader the evidence in the final column. This review covers the public documentation collection. Report and Storybook interfaces have dedicated product checks. Repository design records and package READMEs have separate audiences and publishing rules.

| Page | Reader’s job | Review | Deciding evidence or change |
|---|---|---|---|
| [index](../../npm/site/src/content/docs/index.md) | Choose a first task | Revised | A repository reviewer can reproduce a broken link. A catalog user can investigate a disputed owner. |
| [start/quickstart](../../npm/site/src/content/docs/start/quickstart.md) | Tutorial | Revised | A renamed file yields exit 1 and a named missing path. Restoring it yields exit 0 against the original baseline. |
| [start/install](../../npm/site/src/content/docs/start/install.mdx) | Procedure | Retained | The CLI and Workspace connector have separate prerequisites. The release guidance identifies when a source build is needed for init. |
| [start/portal](../../npm/site/src/content/docs/start/portal.md) | Tutorial | Revised | Alice sees an unverified Ledger owner. Bob sees the silver branch-protection rule that caps checkout-web at bronze. |
| [start/run](../../npm/site/src/content/docs/start/run.md) | Procedure | Retained | The checkout pins the toolchain and provides fixture tests for verifying the source build. |
| [start/versions](../../npm/site/src/content/docs/start/versions.mdx) | Procedure | Retained | A rollout decision uses the installed version, committed lock, readiness probe and allowed and restricted reads. |
| [start/troubleshooting](../../npm/site/src/content/docs/start/troubleshooting.md) | Troubleshooting | Retained | A healthy process can still return 503 on readiness. Follow the problem code and recheck the original operation. |
| [start/cli](../../npm/site/src/content/docs/start/cli.mdx) | Reference | Retained | A searchable command catalog reads the CLI’s help. An installed binary’s help identifies the options available there. |
| [operators/index](../../npm/site/src/content/docs/operators/index.md) | Choose a delivery mode | Revised | CI produces a merge verdict, static hosting publishes a snapshot and a server supports permissioned reads. |
| [operators/portal](../../npm/site/src/content/docs/operators/portal.md) | Procedure | Revised | Plan both manifests on the same fixture and inspect a changed rule before accepting a score drop. |
| [operators/ci](../../npm/site/src/content/docs/operators/ci.mdx) | Procedure | Retained | The committed baseline and choice of CI mode determine whether a new failure or stale baseline stops a merge. |
| [operators/deploy](../../npm/site/src/content/docs/operators/deploy.md) | Procedure | Retained | A deployment needs identity, persistence and connector configuration. A sample read complements readiness. |
| [operators/observability](../../npm/site/src/content/docs/operators/observability.md) | Troubleshooting | Retained | Start from the affected read and correlate status, latency, logs and traces before attributing a failure. |
| [operators/access](../../npm/site/src/content/docs/operators/access.md) | Procedure | Retained | Two callers can see different evidence. An allowed and a denied or redacted read exercise the configured authorization model. |
| [operators/secrets](../../npm/site/src/content/docs/operators/secrets.md) | Procedure | Retained | Logical names resolve through environment, files or providers. An unresolved value is omitted and the operator can inspect the binding. |
| [operators/actions](../../npm/site/src/content/docs/operators/actions.md) | Procedure | Retained | The author defines inputs, effects and a verification condition. The fixture tests include approval and refused requests. |
| [operators/federate-actions](../../npm/site/src/content/docs/operators/federate-actions.md) | Tutorial | Retained | Parent and child have separate responsibilities for approval and execution. A key mismatch leads to a specific recovery path. |
| [operators/publish](../../npm/site/src/content/docs/operators/publish.mdx) | Procedure | Revised | Choose a self-contained HTML file or an Astro route. The integration options link now reaches the workspace that implements it. |
| [operators/standards](../../npm/site/src/content/docs/operators/standards.md) | Procedure | Retained | Use a campaign to track a goal, a waiver for a scoped finding and a hearing when a team challenges the rule itself. |
| [operators/compiled-skills](../../npm/site/src/content/docs/operators/compiled-skills.md) | Procedure | Retained | The author supplies verification instructions and the operator binds them to the local scorecard. Test discovery and drift. |
| [operators/assessments](../../npm/site/src/content/docs/operators/assessments.md) | Procedure | Revised | Inspect the assessor’s citations separately from the rubric’s guidance before using a verdict. |
| [operators/manifest](../../npm/site/src/content/docs/operators/manifest.md) | Reference | Retained | A minimum manifest validates with an empty catalog. The schema and main-field table lead to inputs for populating it. |
| [authors/index](../../npm/site/src/content/docs/authors/index.md) | Procedure | Retained | A package author can start with passing and failing fixtures, then ship a pinned include and lockfile. |
| [authors/connectors](../../npm/site/src/content/docs/authors/connectors.md) | Procedure | Retained | The scaffold and protocol driver expose a named record ID. The guide links to SDKs and the specialized connector standard. |
| [authors/connector-quickstart](../../npm/site/src/content/docs/authors/connector-quickstart.mdx) | Tutorial | Retained | Inspect the raw record, then its mapped catalog entity. These are two distinct checkpoints for an implementation. |
| [authors/secrets](../../npm/site/src/content/docs/authors/secrets.md) | Procedure | Revised | The author can rehearse an absent required field and give the operator a diagnostic naming the binding. |
| [authors/npm](../../npm/site/src/content/docs/authors/npm.mdx) | Reference | Revised | Choose Vue components for a view or the Astro integration for a snapshot. Both API links now reach their published source directories. |
| [users/index](../../npm/site/src/content/docs/users/index.md) | Choose a client | Revised | A permitted user can trace a bronze score to an unprotected branch. Redacted evidence calls for an authorized reviewer. |
| [users/actions](../../npm/site/src/content/docs/users/actions.md) | Procedure | Retained | The returned run state distinguishes awaiting approval, proposed and verified effects, including a successful process exit while a change is pending. |
| [users/refresh](../../npm/site/src/content/docs/users/refresh.md) | Tutorial | Retained | A targeted read of the moved document produces a new snapshot. Check the actual field to see whether its value changed. |
| [users/api](../../npm/site/src/content/docs/users/api.md) | Reference | Retained | A client can distinguish an invalid minimum snapshot from a version still being published by reading the HTTP status and problem code. |
| [agents/reads](../../npm/site/src/content/docs/agents/reads.md) | Procedure | Revised | An agent can use the fixture’s ownership score and rule-level explanation to answer why checkout-web falls short of silver. |
| [maintainers/index](../../npm/site/src/content/docs/maintainers/index.md) | Procedure | Revised | A docs PR records the decision, source or fixture, and result that a reviewer can check. |
| [maintainers/sdk-docs](../../npm/site/src/content/docs/maintainers/sdk-docs.md) | Procedure | Retained | Public imports and configuration need consumer contracts. Run the actual doctest or packaged example to verify usage. |
| [maintainers/writing](../../npm/site/src/content/docs/maintainers/writing.md) | Publishing standard | Revised | The reader’s decision selects the page form, the evidence and the verification method. |
| [philosophy/index](../../npm/site/src/content/docs/philosophy/index.md) | Explanation | Revised | Readers can inspect a two-team disagreement or try an adoption audit in their own project. |
| [philosophy/dissent](../../npm/site/src/content/docs/philosophy/dissent.md) | Explanation | Retained | A team’s declaration, waiver, and silence have different implications. The steward can check the team’s evidence and decision rights. |
| [philosophy/agent-trials](../../npm/site/src/content/docs/philosophy/agent-trials.md) | Research | Retained | Agent counts, repositories, controls, counterexamples and limitations bound the claims about reacting to a defective standard. |
| [philosophy/meta-standard-rebellion](../../npm/site/src/content/docs/philosophy/meta-standard-rebellion.md) | Explanation | Retained | A recorded challenge names the requirement and the steward who can revise it. The linked hearing supplies the case history. |
| [reference/index](../../npm/site/src/content/docs/reference/index.mdx) | Choose an interface | Revised | A live HTTP/MCP read and a configuration change reviewed in Git point to different contracts. |
| [reference/contracts](../../npm/site/src/content/docs/reference/contracts.mdx) | Reference | Revised | Operators can move from the schema index to the published Workspace or Runner settings without searching the repository. |
| [reference/connector-protocol](../../npm/site/src/content/docs/reference/connector-protocol.md) | Reference | Retained | The stdio exchange distinguishes registration, scans and a missing targeted read. The worked tutorial provides a runnable consumer. |
| [reference/mcp](../../npm/site/src/content/docs/reference/mcp.mdx) | Reference | Retained | The build lists built-in tools. A client discovers the actual running portal’s tool schemas with tools/list. |
| [reference/sdks](../../npm/site/src/content/docs/reference/sdks.md) | Reference | Revised | A connector author chooses a collection runtime. A UI author can go directly to the packages that present collected records. |
| [concepts/capabilities](../../npm/site/src/content/docs/concepts/capabilities.md) | Choose a deployment | Revised | The source-labelled organization snapshot demonstrates shipped report composition. Hierarchy-wide roll-up rules remain a proposal. |
| [concepts/catalog](../../npm/site/src/content/docs/concepts/catalog.md) | Explanation | Revised | A three-stage diagram follows the fixture’s missing runbook from Workspace record through catalog entity to reviewer decision. |
| [concepts/dx-benchmarks](../../npm/site/src/content/docs/concepts/dx-benchmarks.md) | Research | Retained | Published losses and inconclusive results qualify claims. The reader can inspect the comparison arms and success criteria. |
| [concepts/glossary](../../npm/site/src/content/docs/concepts/glossary.md) | Reference | Revised | Two reading paths connect terms used in a finding and in publishing a package. |
| [concepts/layers](../../npm/site/src/content/docs/concepts/layers.md) | Explanation | Retained | The role table identifies the owner of a package, portal or app and distinguishes available work from planned tooling. |
| [concepts/scorecards](../../npm/site/src/content/docs/concepts/scorecards.md) | Explanation | Revised | Independent lint and formatting results give two different repairs even though both scripts fail the same overall standard. |
| [compare/index](../../npm/site/src/content/docs/compare/index.md) | Choose an evaluation | Revised | Use one decision and one repository for a pilot, and record ownership and evidence before choosing a system. |
| [compare/backstage](../../npm/site/src/content/docs/compare/backstage.md) | Comparison | Retained | The existing coexistence pilot measures field ownership and contradictory claims on one repository. Its measured benchmarks identify the tested version. |
| [compare/betterer](../../npm/site/src/content/docs/compare/betterer.md) | Comparison | Revised | Rehearse one new finding against the existing baseline and ask whether another report helps reviewers. |
| [compare/cortex](../../npm/site/src/content/docs/compare/cortex.md) | Comparison | Revised | Evaluate the same rule against a populated and a missing field before translating a scorecard. |
| [compare/dx-fabric](../../npm/site/src/content/docs/compare/dx-fabric.md) | Comparison | Revised | Determine whether the decision needs fleet SQL, survey data or one checkout before choosing where the check runs. |
| [compare/linters-and-formatters](../../npm/site/src/content/docs/compare/linters-and-formatters.md) | Comparison | Revised | Compare rule, line and file with the native scanner. The public SARIF fixture gives a reproducible result. |
| [compare/openssf-scorecard](../../npm/site/src/content/docs/compare/openssf-scorecard.md) | Comparison | Revised | Compare a low score with an inconclusive check before adopting a gate. The guide links to local prerequisites and a replay. |
| [compare/opslevel](../../npm/site/src/content/docs/compare/opslevel.md) | Comparison | Revised | Ask both a service owner and a standards owner to evaluate one campaign requirement. |
| [compare/port](../../npm/site/src/content/docs/compare/port.mdx) | Comparison | Revised | Trace one ownership change, its mapping and the source that takes precedence when the owners disagree. |
| [compare/acknowledgments](../../npm/site/src/content/docs/compare/acknowledgments.md) | Attribution | Revised | Each credited project or protocol links directly to its upstream source. |
| [demo/observability](../../npm/site/src/content/docs/demo/observability.md) | Live demo | Retained | A guest can generate a request and use its trace ID to join a log row and span. Quiet windows can lack enough data for a percentile. |
| [demo/organization](../../npm/site/src/content/docs/demo/organization.mdx) | Published demo | Revised | A workflow finding belongs to a source in the snapshot. The upstream run and time matter when investigating an incident. |
| [demo/report](../../npm/site/src/content/docs/demo/report.md) | Published demo | Revised | Open the docs scorecard, inspect a rule, then decide what still needs a reader to verify. |

## Evidence and limits

Reviewed 63 pages and revised 32. Three source links to retired directories on the npm and static publishing pages now reach the workspace packages. The capability correction follows the [federation design](../design/federation.md#4-results-up-how-a-parent-sees-its-children) and [organization example](../../examples/github-org-federation/).

The walkthroughs use a disposable checkout and the reference portal fixtures. A fixture establishes what a reader can reproduce with those inputs. Whether new readers choose the right starting path or finish faster remains an open usability question. [Publishing criteria](../../npm/site/src/content/docs/maintainers/writing.md#show-when-a-capability-is-useful)
