# Component portals in a monorepo

*Status: implemented in the CLI and report read model, D01M8M71YXE5TZSS5Y1KP5JX5YB. This design concerns the box that evaluates and publishes standards. The operator SDLC owns the declarations. The maintainer SDLC verifies composition against the checkout.*

## Proposal and rationale

Give each component with distinct evidence, standards or maintainers its own ordinary Seikika manifest. Its parent names only its immediate children. A component may introduce further portals, including a grouping portal with no kinds of its own. Operators can evaluate a leaf in isolation or publish the entire checkout as one report. Existing single-portal commands still operate on one manifest.

| Prior implementation | How it handles a nested tree | Decision for Seikika |
| --- | --- | --- |
| Bazel packages | A BUILD file establishes a package boundary. Directories without one belong to the enclosing package. A subpackage can own a different build graph. | Give each declared component its own working directory and evaluator. Ordinary directories need no portal. A connector's configured globs still determine its evidence scope. |
| EditorConfig | Reads matching configuration files along the path to a file. A root marker stops the search and nearer settings take precedence. | Locality is useful for authoring. Silent overrides would let the meaning of a published scorecard change by directory. Each portal explicitly includes the standards packages it adopts and supplies its own parameters. |
| Kustomize | A base can be consumed by several overlays. An overlay selects its bases and supplies its own patches and resources. | Separate reuse from topology. Use existing package includes to share definitions. A component edge carries evaluated results, so the parent does not need every child's connector, kind and rule in one global namespace. |
| The Update Framework | Delegated targets roles use the same metadata model as their parent and can delegate again. Parents identify the scopes and keys they trust. | Use one repeatable direct-edge declaration and preserve its chain as provenance. Exporting a score grants no right to dispatch actions. Seikika uses the existing publication and action trust boundaries. |
| GitLab namespaces | Each subgroup has one parent. Group visibility, inherited membership, and project sharing affect which resources a reader can discover. | Model namespace ownership with direct parent edges and full paths. Choose separately where a group needs a standards portal and who may receive its report. |

## Working contract

A parent can declare the following edge.

```yaml
federation:
  components:
    payments: {directory: services/payments}
```

The connector working directory for this child is `services/payments` inside the parent's working directory. The default manifest location is `.seikika` inside the child. An optional `portal` accepts a file or portal directory there. A component may use `directory: .` to evaluate another manifest against the same checkout. The tree root's working directory is the directory containing its manifest, or the parent of that directory when it is named `.seikika`. Includes, fixtures and staged artifacts continue to resolve relative to their owning manifest.

| Operator intent | Command or behavior |
| --- | --- |
| Review the declared tree | `seikika validate PATH --tree --format json` lists qualified sources and validates manifests, referenced files and fixture messages. |
| Reproduce an individual score | From the component's working directory, run `seikika report .seikika`, or supply its alternate manifest. Its tests, campaigns, decisions and baseline belong to that portal. |
| Publish checkout results | `seikika report PATH --tree -o web --out DIR` produces the offline viewer and its report.json. Tree mode defaults to publication JSON on stdout. It also supports HTML, fixture inputs and connector skips. Pass the root’s `--baseline FILE` to gate its scores and publish its recorded campaign progress. Seikika.com uses this mode for its maintainer report. |
| Use the results in a hosted parent | Stage the generated report.json under the receiving portal and declare its path and audience in `federation.reportSources`. The same artifact works for guest, operator and offline views under the existing publication policy. |

Traversal follows declarations, without a filesystem search. The CLI resolves the entire topology before starting any connector. Missing manifests, duplicate visits including cycles, escaped directories and conflicting declared source keys identify the failing edge. The tree report runs live in-image connectors in each node's working directory. This is a build of trusted checkout code. A hosted portal reads the staged artifact and does not execute the component build.

To replay observations from remote or in-image connectors, pass an [evidence plan](evidence-admission.md) with `--evidence-plan PATH`. Name each source by its component path (such as `./payments`) and connector. The CLI checks all required imports before starting any live connector. Use `only` for a fully staged tree, `mixed` to collect the remaining in-image connectors live, or `--fixtures` alone for sample data. A checkout pin also makes a single-portal report or assessment use the manifest directory (its parent for `.seikika`) for live collection. Staged parts stay relative to the plan.

Results move upward with their local entity, scorecard, campaign and rule identities. The source path consists of parent-selected key segments. Equal leaf names in separate branches are independent. A declared alias may follow any number of segments. The viewer resolves intermediate aliases in the declaring portal's namespace and carries the original observation to the canonical row. An explicit outer alias takes precedence for the same observation. Root scorecards and ratchets still use root evidence. A single aggregate grade across unrelated standards would require a separately defined parent policy.

Short publications retain nested `children` arrays. To keep a deep tree readable by the existing bounded JSON decoder, a publisher switches to a shallow `sourceTree` table beyond 24 inline edges or when incorporating a table. Each entry carries the usual child envelope and a `parent` index. Zero denotes the publisher, and the first entry has index one. A publisher rebases indices at the next hop. This is a wire encoding threshold. Every source remains addressable in the viewer, alias resolver and decision summary. The existing per-artifact byte limit still applies.

A team can adopt the [meta-scoring package](../../packages/meta-scoring/README.md) in its own component. Seikika describes the component's own portal and reads its assessments ([reserved kinds](./reserved-kinds.md)), so rule-quality and review findings travel with their originating component. The monorepo fixture uses this in the Rust runtime and gives the web team independent policy. To describe other portals with it, list them in `portal.describes`.

## GitLab group, project and component boundaries

Consider a project hosted at `acme/commerce/payments/platform/store`. The GitLab connector reads visible descendant groups, paginates the project listing with `include_subgroups=true`, and emits full group paths. Each subgroup record names its immediate parent. The project record carries its numeric ID and the full owning `namespace`. The [example manifest](../../examples/nested-monorepo/.seikika/seikika.yaml) maps these into `Group.parent` and `Project.namespace` edges. The project keeps its ID if its namespace path changes. Group IDs in this mapping are path-based, so a group rename requires updating aliases that use the old path.

A group that owns standards can publish a versioned package. Project and component portals select it explicitly. A project CI job can build one tree report, a subgroup portal can stage approved project publications, and the group above it can stage that subgroup's report. Intervening groups with no standards of their own need no manifest. The checked-out project can branch further into application and infrastructure components regardless of namespace depth.

GitLab documents a maximum of 20 subgroup levels and recommends at most five for performance. The Seikika topology has no corresponding level count. A limited token may see only part of a subtree. GitLab's group project listing includes shared projects by default, so use the project's owning namespace for its parent. Keep inaccessible parent references unresolved. Direct membership, project visibility, shared access and permission to publish results remain distinct decisions.

## Selecting a subgraph in Seikika for Seikika

| Candidate | Evidence from the checkout | Decision |
| --- | --- | --- |
| Benchmark authoring | An existing portal reads saved proposal designs and grader observations with its own runner. It owns the `BenchmarkProposal` kind, its calibration fixtures and the `benchmark-authoring` scorecard. It shares the normal benchmark definitions. | Mount it as `benchmark-authoring` with `directory: .`. The parent can see which proposals need work without absorbing proposal evidence collection or its local rules. |
| Schema and npm authoring | The narrow `edit-schema` and `edit-package` portals include the production rule fragments. Their collectors intentionally select the inputs needed for an editor's per-file check. | Keep these as direct authoring entry points. Mounting them would repeat the same repository scores without adding a distinct standard or finding. |
| Good Standard, Bad Standard site | Its scoring portal owns a different rubric, but the site's build turns the live standards catalog into input records in a temporary portal. The committed scoring fixture is calibration data. | A future site publication should come from that production build. Mounting the fixture would present example verdicts as the site's actual catalog. |

In the live self-report, the child evaluated 27 benchmarks and three proposals. All 27 benchmark scores agreed with the root. The child's full catalog and score maps agreed with a standalone run. Two proposals reached `challenged`. The `report-to-checkout` proposal reached `registered` and failed `grader-survives-challenges`. This is a finding the child adds to the maintainer report. The [fixture walkthrough](../../examples/nested-monorepo/README.md) and [research log](../research-log/2026-11-29-nested-component-portals-in-a-checkout-and-on-gitlab.md) record the other checks.

For the reader workflow, see [exploring relationships](relational-exploration.md).

## Sources

- [Bazel packages and subpackages](https://bazel.build/concepts/build-ref#packages)
- [EditorConfig file processing](https://spec.editorconfig.org/#file-processing)
- [Kustomize bases and overlays](https://kubernetes.io/docs/tasks/manage-kubernetes-objects/kustomization/#bases-and-overlays)
- [TUF delegated targets metadata](https://theupdateframework.io/docs/metadata/#delegated-targets-metadata-role1json)
- [GitLab subgroups](https://docs.gitlab.com/user/group/subgroups/) and [Groups API](https://docs.gitlab.com/api/groups/)
- [Seikika federation inventory and publication access](federation-inventory.md) and [federated actions](federated-actions.md)
