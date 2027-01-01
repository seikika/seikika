# Seikika v1: Implementation Specification

*Status: implementation contract, 2026-11-20 (decision D50). This is the document an implementing
agent builds from. [decisions.md](./decisions/README.md) says what was decided and why; the design docs
explain the reasoning; this spec says **exactly what v1 must do**, in what order, and how to tell when
it's done. The [reference portal](../examples/reference-portal/README.md) is the executable anchor.*

**Precedence when documents disagree:** [decisions.md](./decisions/README.md) → this spec → design-doc status
banners → design-doc bodies → [plan.md](./plan.md). Anything a design doc describes but this spec
doesn't list is **not in v1**.

---

## 1. What v1 is

The [Phase 1 goal](plan.md) is to turn professional judgment into executable knowledge.
Use the reference examples to show what each check establishes and what remains open for
review. The implementation requirements below define the v1 contract.

One Rust server, shipped as **one container image plus Postgres** (G1), that:

1. ingests records from connectors (GitHub, git catalog files, an IdP) and asks them for scoped
   refreshes;
2. recomputes every derived value (entities, ownership, scorecards, authorization tuples, action
   options) from a consistent snapshot whenever inputs change;
3. answers agents and people through **MCP, REST, a CLI and a minimal UI**, with OpenFGA-backed
   permissions and owner-only facets;
4. runs **self-service actions** with preview, confirmation, durably recorded runs and verification;
5. is configured only by a **manifest in git**, with `validate`, `test`, `plan`, `build`, `deploy` and
   `verify` as the operator SDLC (G2, layer 3 of [the four SDLC layers](./sdlc.md));
6. gives apps built on a portal (the user SDLC, layer 4) a versioned `/v1` API, stable MCP tool
   names and snapshot ids for reproducible reads; and is itself built under the maintainer SDLC
   (layer 1): every milestone below ends in executable checks
   ([maintainer-sdlc.md](./design/maintainer-sdlc.md)).

The acceptance bar is the reference portal: an implementation is done when it passes §11 against
[`examples/reference-portal`](../examples/reference-portal/README.md).

## 2. Scope

| In v1 | Deferred (and the decision that deferred it) |
|---|---|
| Manifest (YAML/JSON) + JSON Schema; TypeScript builder that prints it | Python SDK, Pulumi-style language hosts (D41) |
| CEL for mappings, computed fields, rules, conditions, options | WASM functions (D41); own CEL type checker (critique C4) |
| Full recompute from a Postgres snapshot | DBSP, logical-decoding change log, checkpoints, epochs (D37) |
| OpenFGA in the image (co-process by default), reading a tuple view | c-archive linking (Q11), external OpenFGA as the default |
| Runs recorded in Postgres (`seikika.runs`) under a per-run lease; long work in detached executors | A durable workflow engine in core: out of scope ([D01M938EYJJEDCA61SXAB3YS1F7](./decisions/D01M938EYJJEDCA61SXAB3YS1F7.md)); Temporal, Argo or Restate run behind an executor |
| Ingest API + connector control channel | A governed connector standard (D42) |
| MCP (curated tools), REST + OpenAPI, CLI, minimal UI + UI extension contract | GraphQL (D43); `@seikika/ui` persona Storybook beyond the default kit (D40) |
| In-image, HTTP, GitHub Actions and webhook executors | Argo, k8s Job, template + PR executors |
| Differential + property tests; the reference model | Deterministic simulation, Antithesis (D44) |
| Postgres full-text search over entities | tantivy, vectors, context lake (plan Phase 4). Documentation and API search is in process ([documents.md](./design/documents.md) §5) |
| Postgres-backed history of snapshots (summary counts) and of scorecard results by day ([dashboards.md §5](./design/dashboards.md#5-the-history-of-results-as-built)) | History of facts, analysis tools, dashboards |
| Run results through API, MCP and UI; an inbox for approvals, run results and connector messages ([notifications.md](./design/notifications.md#8-the-inbox-as-built)), with email and webhooks ([§9](./design/notifications.md#9-outside-the-portal)) | GitHub App dashboard issues, PR checks (Phase 2) |

## 3. Milestones

Each milestone ends in exit criteria an agent can check. Build in this order; later milestones assume
earlier ones. Tracks in [AGENTS.md](../AGENTS.md) map onto these. Every milestone is closed under the
[maintainer SDLC](./design/maintainer-sdlc.md) (its exit criteria are scripts and tests). By the
[SDLC layer](./sdlc.md) each mainly serves: M1 and M6 the operator SDLC (`test`, `plan`, then
`build`/`verify`/deploy); M2–M5 the user SDLC (REST, authorization, MCP, CLI, actions), with M3's
`.fga.yaml` tests and M4's `connector test` also serving operators.

| # | Milestone | Delivers | Exit criteria |
|---|---|---|---|
| **M0** ✅ | Skeleton | Cargo workspace (§4), `seikika validate` (done 2026-11-20: [research log](./research-log/2026-11-20-m0-seikika-validate.md)) | Validates the reference `seikika.yaml` with the same results as `tools/validate.py`, including cross-reference errors; rejects the negative cases recorded in the [research log](./research-log/2026-11-20-reference-portal-manifest-and-messages-against-the-schemas.md) |
| **M1** ✅ | Derived state | `MemStore`, NDJSON fixture loader, the §6 pipeline behind `DerivedState`, `seikika test`, `seikika plan --local` | **Byte-identical** `expected/*.json` and `authz/tuples.expected.json` vs `tools/reference.py`; all `tests/*.test.yaml` pass; a plan between two manifests lists changed fields, levels, tuples and options; 100k-entity synthetic run under the §10.4 budget |
| **M2** ✅ | Postgres and API | `PgStore` (§8), ingest endpoint, snapshot loop, REST reads (§7.2), snapshot ids | Same outputs as M1 when fixtures arrive through `POST /v1/ingest`; `min_snapshot` read-your-writes works; restart loses nothing |
| **M3** ✅ | Authorization | Authn (IAP JWT, OIDC, PAT), OpenFGA co-process over the tuple view, facet shaping, `seikika test` runs `.fga.yaml` | Reference `authz/model.fga.yaml` passes through `Authorizer`; A3/A4/A10 behave as specified; a membership removal is enforced within 60 s |
| **M4** ✅ | Agents and connectors | MCP (§7.3), CLI (§7.7), the read pages of the [minimal UI](./design/minimal-ui.md), connector runtime with control channel (§7.4), GitHub, git-files and SCIM connectors | Acceptance A1–A5 and A11; connector conformance kit passes for all three connectors |
| **M5** 🔶 | Actions, federated (**unpaused**, D01M86BY3YQX3SA1W99QXF1QA1H, after the [self-service review](./self-service-review.md); design: [federated-actions.md](./design/federated-actions.md)) | Executor protocol (§7.5), run lifecycle (§6.6), previews and tokens, approvals, verification, federation (actions up, runs down, signed approvals), run records under a lease (§8.1), UI extension contract (§7.6), the minimal UI's action, run and approval pages, the `github` connector's actions. **Built:** the lifecycle in `seikika run` and `seikika serve` (REST, MCP), the `command`, `change`, `github-workflow`, `gitlab-pipeline`, `connector` (actions as connector commands, D01M93WWPNRQ4ZACJ7HX61CPY54), `webhook` and federated `seikika` executors, with tracked runs, `cancel` and `expect.refresh` verification (action-runs §5), approvals and federation, children listed by git URL with kept clones and a kept signing key (D01M86J769VGE6K5FJJQ76EP4AA). `change` executors that propose or land (`land: push`), runs written through to Postgres (`seikika.runs`) under a per-run lease, checked across two instances by `scripts/action-durability-acceptance.py`. Durable step execution is out of scope (D01M938EYJJEDCA61SXAB3YS1F7). The portal's action forms, runs and approvals, and the `github` connector's actions (a new service, and Backstage templates), run against a stand-in for GitHub. **Not yet:** the integration test in a GitHub organization | `scripts/m5-acceptance.sh` (built); acceptance A6–A10 with simulated executor and connector; failure-injection properties P9–P12 hold; the sandbox-org integration test passes |
| **M6** ⏸ | Ship (**paused**, D01M7Y46VDDBK2SW6H96ZSG89MP: repo-level value first, [repo-value.md](./design/repo-value.md)) | Image build, Cloud Run deployment, `plan --remote`, `verify`, the operator SDLC workflow, metrics | A12; the reference workflow runs end to end on a sandbox project; `v0.1` tagged |

## 4. Architecture and crates

```
seikika serve (one binary, roles: all | api | worker; default all)
 ├─ api:      REST · MCP · UI host · authn · facet shaping
 ├─ derive:   snapshot loop → DerivedState::recompute → atomic in-memory swap → tuple delta to Postgres
 ├─ connect:  connector runtime (stdio children, long-poll endpoints) · command scheduler
 ├─ runs:     run records under a lease: previews, runs, approvals, verification
 ├─ exec:     executor clients (stdio children, HTTP, GitHub Actions, webhook)
 └─ openfga:  supervised co-process (unmodified upstream binary) on localhost, Postgres datastore
Postgres: inputs, derived tables, runs, audit (§8)
```

Small, shallow workspace; heavy dependencies isolated in leaf crates (D44, D46):

| Crate | Responsibility |
|---|---|
| `seikika-model` | Manifest types (serde), JSON Schema validation, cross-reference checks, entity/value types |
| `seikika-expr` | CEL compile and evaluate (cel-rust), custom functions, error mapping to `unknown` |
| `seikika-derive` | The §6 pipeline behind `DerivedState`; plan diffs |
| `seikika-store` | `Store` trait; `MemStore`; `PgStore` (sqlx); migrations |
| `seikika-authz` | Authn; `Authorizer` trait; OpenFGA client + supervisor; facet shaping; audit |
| `seikika-connect` | Connector runtime, control channel, command scheduler, conformance kit |
| `seikika-exec` | `Executor` trait; stdio, HTTP, GitHub Actions, webhook implementations |
| `seikika-api` | axum REST + OpenAPI generation; MCP (rmcp); UI host; the `Capability` contract for what a portal shows beside its catalog |
| `seikika-serve` | Runs a portal: what `seikika serve`, `push` and `token create` do, and all that a server links. Documentation pages, tool panels and live workloads are private modules in it, each behind `Capability` |
| `seikika-cli` | The `seikika` binary: its subcommands, and the standards tooling (reports, assessments, package installation) |
| `seikika-scaffold` | Runs the steps of a Backstage software template over files in memory |
| `seikika-templates` | Reads what a template fetches and carries out what it publishes, as a previewed and approved action |
| `seikika-secrets` | Secret backends for connector `${secret:…}` resolution (D55) |
| `seikika-telemetry` | OpenTelemetry and Prometheus bootstrap, metric catalog, log bridge (§10.5) |
| `seikika-connector-*` | First-party connectors as separate binaries: `github`, `gitlab`, `git-files` and `scim` read sources, and `github` also carries out actions that change GitHub; `workspace` reads a local checkout and `runner` runs local tools; `federation` finds child portals and `assessments` reads every portal's assessment files ([workspace-debundling.md](./design/workspace-debundling.md)). Third-party connectors may be in any language |
| `executors/*` | First-party executors as separate binaries (any language; Rust or TS) |
| `ui/` | Embedded Astro/Vue UI (TypeScript) |

There is no `seikika-durable` crate and no `Durable` contract: durable workflows are out of core
Seikika ([D01M938EYJJEDCA61SXAB3YS1F7](./decisions/D01M938EYJJEDCA61SXAB3YS1F7.md), superseding D39 and the crate provision of D01M8BGQBN0PZ6PE5389FT1W400).

## 5. The manifest

The schema is [`crates/seikika-model/schema/manifest.schema.json`](../crates/seikika-model/schema/manifest.schema.json)
(`apiVersion: seikika.com/v1alpha1`), compiled into the `seikika` binary;
the [reference portal](../examples/reference-portal/seikika.yaml) exercises the baseline contracts.
The [mixed inventory](../examples/mixed-software-inventory/README.md) adds a cross-kind scorecard,
named collections, bounded relation targets and bilateral cardinality.

| Section | Meaning |
|---|---|
| `portal` | Name, owner, pinned Seikika version |
| `policies` | Named values, readable in CEL as `policy.<name>` |
| `connectors` | Package, runtime (`in-image` or `remote`), config with `${env:…}` and `${secret:…}`, record kinds, required refresh scopes, freshness per record kind |
| `surfaces` | Other products' APIs served behind `/x/<name>/`: name, package (`builtin:<name>` is `seikika-surface-<name>`, or an executable), config and `maxRequestMiB` (D01M96X8TGAM7WXTFXRARRX1PCQ, [surfaces.md](./design/surfaces.md)) |
| `kinds` | Fields (types, facets, computed, authority), relations, identity sources, per-field source precedence, write-back, mapping rules and optional `implements` contracts |
| `traits` | Named field contracts implemented by concrete kinds. An implementing kind may have observations with missing values. |
| `collections` | Named views selecting either concrete `kinds` or a `trait`. Optional shared columns, scalar equality filter, and card facts selected by discriminator. |
| `scorecards` | Exactly one subject selector (`kind` or `trait`), owner, ordered levels, `appliesTo`, rules (`check`, `fix`) and facets. An optional `role` of `meta` or `standard` overrides classification by the targeted kinds. Optional `track` and `compare: {subject, peers, verdict}` (`verdict` is `anyBehind` or `majority`, D01M87WF2QZVPTD8CGDZKY133CD), with per-rule `value`, `better` (`lower` or `higher`), `unit` and `tolerance`, for a comparative scorecard (D01M857ZB468ZM2YS6GNSEG6YB9) |
| `tracks` | Long-term programs: name, owner, optional title/description (D01M7Y11G0YZT23W26Z9D3XW68Y) |
| `campaigns` | Time-bound goals: owner, `includes` (`scorecard` + `atLeast` and/or `rules`), dates, `targetPercent`, milestones, optional `track` / `draft` / `status`, `reminders` to the owners of what falls short |
| `authz` | OpenFGA model and tests; tuple derivations (static or CEL per kind) |
| `actions` | Inputs (JSON Schema + `enumFrom`), permission, approval, preconditions, context lookups, executor, `expect` (postcondition, refresh, within) or `unverified: true`, annotations, MCP promotion, UI bundle |
| `ui.bundles` | Built JavaScript that the portal serves, and the pages it adds (D01MB4YQ3Y10T6MCGN50DF3PJBF, [ui-bundles.md](./design/ui-bundles.md)) |
| `include` | Source-only: other YAML files merged into the canonical manifest (D54) |
| `mcp.instructions` | Server instructions shown to agents |
| `tests` | Test files (§11.2) |

**Sources and the canonical manifest (D53–D55).** A portal's source is one YAML file, several YAML files
joined by a top-level `include` list (globs; sources only), or a TypeScript program using the
[builder](./design/typescript-builder.md). `seikika build` turns any of them into **one canonical,
key-sorted `manifest.json`**, which is what the server loads, `plan` diffs and the image hash covers.
Neither the builder nor `build` resolves `${env:…}` or `${secret:…}`; the server does at start-up.
Diagnostics on a value from an included file or package fragment name that file and the JSON
pointer inside it, not the merged document (D95).

**Action inputs (D58)** use the form-renderable JSON Schema subset in
[minimal-ui.md](./design/minimal-ui.md) §4, so every action has a generated form.

**Validation (`seikika validate`)** runs the JSON Schema, then cross-reference checks: map rules name
declared connectors and record kinds; precedence lists name sources some rule provides (or `native`);
scorecards and actions name declared kinds and levels; refreshes name declared connectors; UI bundles
exist; action inputs stay within the form-renderable subset; every CEL expression compiles with the
variables available at its site (§6.2).

**The TypeScript builder** (`@seikika/manifest`, [design](./design/typescript-builder.md)) is a typed
library whose only output is this JSON. CI keeps it honest: the TS reference portal must equal
`seikika.yaml` ([prototype](../experiments/typescript-builder/README.md): identical), its output must
pass the schema, and its negative type tests must fail to compile.

## 6. Derived-state pipeline (semantics)

The reference model is [`tools/reference.py`](../examples/reference-portal/tools/reference.py); where
prose and the model disagree, fix one of them in the same commit.

### 6.1 Snapshots

- Inputs: raw records (latest per connector + record kind + external id), deletions, native values.
- Every committed ingest batch or native write obtains an **input version** from a Postgres sequence while holding a transaction lock through commit. Aborted transactions may leave gaps. Stop older writers before upgrading a shared database to this protocol.
- The derive loop takes a `REPEATABLE READ` snapshot, recomputes everything, and swaps the result in
  memory atomically. Recompute is debounced (default 500 ms after the last change, at most 5 s
  behind under continuous change). Instances that share a database look for changes ten times a
  second. They start on one together, so reads wait less for an instance that is not done yet.
- **Snapshot id** = `<input version>.<manifest hash prefix>`. Every response carries it
  (`X-Seikika-Snapshot`, MCP `_meta`); reads accept `min_snapshot` and wait up to 10 s for it.

### 6.2 Stages and CEL variables

| Stage | Input | Output | CEL variables |
|---|---|---|---|
| 1. Map | Records | Fragments per `(entity id, source)`; relation edges | `record`, `observedAt` (the envelope's `observed_at`, or null; D01M8VRYSQN2FXT38V61ZXJZSGP), `connector` (the entry that delivered the record; D01MAP987FEWP484WMBDM9Q7YC3), `policy` (D01M96RQE7Z3Y49AQTJZNDGBAZ7) |
| 2. Native | Native values | Fragments with source `native` | — |
| 3. Existence | Fragments | Entities (only if a source in `identityFrom` has a fragment); orphans | — |
| 4. Merge | Fragments | Field values + provenance per field | — |
| 5. Authority | Merged fields, Groups | Authority fields (e.g. `ownership`) | — |
| 6. Relations | Edges | `inbound.<relation>` lists (empty list when declared but absent) | — |
| 7. Computed | Entities | Computed fields | `entity`, `inbound`, `policy`, `paths` (with `traverse`) |
| 8. Scorecards | Entities | Per rule `pass | fail | unknown`; level or `skipped` | `entity`, `policy` |
| 8b. Campaigns | Scorecard results | Per campaign: status, `inScope` / `meeting` / `percent`, per-entity gaps | (from scores) |
| 9. Tuples | Entities | Sorted, de-duplicated OpenFGA tuples | `entity`, `policy` |
| 10. Options | Entities | Sorted `enumFrom` options per action input and entity | `entity`, `policy` |

Beside these stages, `kinds[].documents[]` places records' pages and API definitions on entities, with stage 1's variables (D01MANV7038F095X46PTNC0SZRP, [documents.md](./design/documents.md)). No stage reads them.

Beside these stages, `kinds[].workloads` finds the records of an entity's running workloads when they are read, with `entity` and `policy` (D01MAP48TAJWBHMQ4JQ8W2V42N0, [kubernetes-workloads.md](./design/kubernetes-workloads.md)). No stage reads them. The manifest's `panels` are evaluated the same way (D01MAR2918JH5W2SB8DNP1JS1DK, [tool-panels.md](./design/tool-panels.md)).

Before stage 1, a rule `from: '*/<record kind>'` becomes one rule per connector entry whose `records` list that kind, in declaration order, and `connector:*` in `identityFrom` and `sources` becomes those entries' labels in the same order, so the order entries are declared is their precedence (D01M96RQE7Z3Y49AQTJZNDGBAZ7).

Rules, in order of importance:

- **Map:** `id` must return a string `<kind-lowercase>:<name>`; `set` returns a map whose `null`
  values mean "no value from this source". Fragments from several records with the same id and source
  are merged in record order. A map error rejects the record and records a diagnostic; it never stops
  the pipeline.
- **Merge:** for each non-computed, non-authority field, take the first source in
  `sources.fields[field]` (else `sources.default`) that has a value. Provenance records which source
  won. Sources not in the list are ignored for that field, never silently used.
- **Authority (`codeowners`):** owners of `path` = the last matching CODEOWNERS rule (`*`, `/exact`,
  glob). A team (`@acme/payments`) maps to the reserved Group whose `externalIds` hold
  `github:acme/payments` or `gitlab:acme/payments`. Claim present and backed → `verified` (owner = claim);
  claim not backed → `unverified` (no owner; claim kept); no claim and exactly one owning team →
  `inferred`; otherwise `none`. Only `verified` and `inferred` owners produce authorization tuples.
- **Scorecards:** `appliesTo` false yields `skipped`. An applicability error records unknown scope.
  A rule whose evaluation errors, for example because a field is missing, yields `unknown`. When the
  reason is not missing data, the operator gets a `rule.error` diagnostic ([cel-contract.md](./design/cel-contract.md) §4).
  A trait-scoped expression receives the stable ID and the trait's declared fields.
  A level advances when it has a known result and its known rules pass or are waived. An
  all-unknown level stops advancement. A subject with no known results displays `none`.
- **Determinism:** every output is sorted; the same manifest and inputs produce byte-identical JSON
  (P1). Records are processed in (connector, record kind, external id) order, so arrival order never
  matters.
- **Named relations** resolve against the merged entity IDs and concrete kinds. Use
  `relations: {dependsOn: {to: [Component, Resource], many: true}}` when a mapping can point to
  either kind. A single target remains `to: Component`. A mapping emits a list of IDs even for a
  single-target relation. Repeated edges become one link in the source and target views.
  `relation.dropped` reports absent endpoints per declaring kind and relation; `unresolved: ignore`
  suppresses missing-target reports for that declaration. A wrong-kind endpoint always produces
  `relation.wrong-kind` and is excluded from the graph. A separately mapped field still preserves
  what the source observed.
- **Computed fields** see the entity's merged and authority fields, not other computed fields, so
  their evaluation order doesn't matter. `inbound.<relation>` is a lazy list: `size()` and the
  iteration macros (`map`, `exists`, `all`, `filter`) work; indexing and `in` don't (implementation
  note from M1, where converting 2M inbound elements eagerly cost seconds).

#### Following a fixed sequence of relations

A computed field can declare `traverse` with one to six relation names. Each name follows
an outbound edge. Prefix it with `^` to follow an inbound edge. For example, if services
depend on other services, find the active dependencies of their direct dependencies.

```yaml
activeDownstream:
  type: list
  items: string
  facet: operator
  traverse: [dependsOn, dependsOn]
  computed: paths.filter(p, p[1].active).map(p, p[1].id)
```

Only that field's expression receives `paths`. Each complete walk lists visited entities
in order, excluding the starting entity. The first neighbor is `p[0]`. Each step reads the
same pre-computation fields as `inbound`. Directed edges are deduplicated and sorted by ID.
Different walks can end at the same entity, and a cycle can revisit the start. A missing
edge contributes no walk. Validation rejects a step unreachable from every possible kind
at that position. More than 16,384 edge visits for one field on one entity produces
`computed.error` and leaves the field unset. Guard against missing values before scoring.

This is manifest-time policy evaluated on a trusted snapshot. It does not apply a caller's
individual permissions to each hop. Restrict sensitive results and scorecard details to
operators. The incremental engine checks every previously expanded neighbor list, including
empty ones, before reusing a walk. It also checks ordered entity IDs and changed fields
before reusing a computed value. See the [Backstage example](../packages/backstage/fragments/catalog.yaml).

### 6.3 Deletions and safety valves

A `delete` message removes one record. A full `resync` ends with `snapshot_complete` per kind;
records not seen are deleted **only if** no `error` was reported for that kind and the deletion ratio
is below the connector's threshold (default 0.9); otherwise the deletes are held and a diagnostic
raised ([ocean.md](./ocean.md) lesson 6). Scoped refreshes never delete implicitly
([connector-control.md](./design/connector-control.md) §2).

### 6.4 Plan

`seikika plan` recomputes twice over one snapshot (current manifest, candidate manifest) and diffs
entities (fields and provenance), scorecard levels and rule outcomes, tuples (gained and lost access,
as user-level `ListObjects` deltas for affected objects), options, actions and MCP tools. `--local`
uses fixtures; `--remote` uploads the candidate manifest to the portal, which runs the plan
server-side and returns the diff. No production data leaves the portal except the diff, posted on
the PR; the portal repo is the boundary (D16). Built so far: entities, fields, scorecard levels,
tuples, options, actions and MCP tools. A plan interrupted by a restart is not resumed; the
caller retries.

### 6.5 Facets

Each field and each scorecard part has a facet. `public` facets need `can_view`; `owner` facets need
`can_view_details`; `operator` facets need portal `admin`. The service layer removes fields the caller
can't see and adds a redaction marker `{"redacted": true, "requires": "<relation>"}`. A computed value
inherits the most restrictive facet of the fields its CEL reads, unless the manifest declares
`declassify` (D15).

`authz.readers` names groups that may read given fields or scorecard parts besides those the facet admits
(D01MAVGR827VKDRDBAX04BYE6CC). A member still needs `can_view` on the entity, and gains no other part of it.

### 6.6 Action runs

Exactly as [action-runs.md](./design/action-runs.md) §2–§4: preview (Seikika layer always, executor
layer when supported) → confirmation token `sha256(action version, inputs, effects, facts read,
requester, entity)`, valid 10 minutes and spent once by a server → optional approval (run
state in `seikika.runs`, re-checked when each approval arrives; §8.1) → dispatch with idempotency key → progress → executor result →
verification (refresh commands, wait for the snapshot containing the results, evaluate the
postcondition) → terminal state. Preconditions and permission are re-checked at dispatch; a
changed preview returns `preview_stale`, and so does a definition or effects that changed between
the request and the last approval. Approval is atomic: the last approval leaves
`awaiting_approval` under one lock, and an ended run is never overwritten. A postcondition that
held before the run ends `unverified`; a change counts only once its commit is on the base.
Across portals, a parent signs the approvals it passes to a child, and the child checks them
against a key it pinned ([federated-actions.md](./design/federated-actions.md) §5.3).

## 7. Interfaces and contracts

### 7.1 Rust contracts (G3)

Sketches; names and shapes are binding, details are the implementer's. The `Durable` contract
that D39 listed here is removed by [D01M938EYJJEDCA61SXAB3YS1F7](./decisions/D01M938EYJJEDCA61SXAB3YS1F7.md).

```rust
/// Inputs. MemStore for tests and `seikika dev`; PgStore in production.
#[async_trait] pub trait Store: Send + Sync {
    async fn ingest(&self, connector: &str, batch: Vec<ConnectorMessage>) -> Result<InputVersion>;
    async fn put_native(&self, write: NativeWrite) -> Result<InputVersion>;
    async fn snapshot(&self) -> Result<InputSnapshot>;          // consistent read of all inputs
}

/// Derived state. Full recompute in v1; an incremental engine may replace it (D37).
pub trait DerivedState: Send + Sync {
    fn recompute(&self, manifest: &Manifest, inputs: &InputSnapshot) -> Result<Derived>;
}
pub struct Derived { pub snapshot: SnapshotId, pub entities: Entities, pub scores: Scores,
                     pub tuples: Vec<Tuple>, pub options: Options, pub orphans: Vec<EntityId>,
                     pub diagnostics: Vec<Diagnostic> }

/// Authorization. OpenFGA co-process in v1 (Q11); external OpenFGA as a modular option.
#[async_trait] pub trait Authorizer: Send + Sync {
    async fn publish_tuples(&self, delta: TupleDelta) -> Result<()>;   // one transaction
    async fn check(&self, user: &str, relation: &str, object: &str) -> Result<bool>;
    async fn batch_check(&self, checks: &[CheckRequest]) -> Result<Vec<bool>>;
    async fn list_objects(&self, user: &str, relation: &str, object_type: &str) -> Result<Vec<String>>;
}

/// Executors (action-runs §5).
#[async_trait] pub trait Executor: Send + Sync {
    async fn preview(&self, req: PreviewRequest) -> Result<PreviewResult>;
    async fn run(&self, req: RunRequest) -> Result<RunHandle>;          // stream of progress + result
    async fn cancel(&self, run: &RunId) -> Result<()>;
    async fn verify(&self, req: VerifyRequest) -> Result<Option<VerifyResult>>;
}
```

### 7.2 REST API (`/v1`)

[`openapi.json`](../crates/seikika-model/api/openapi.json) is the contract, and
`GET /v1/openapi.json` serves it. It says whom each route is for and what may change
(D01MB50B40DMY7QKQSZZ0WWBJGE, [api-contract.md](./design/api-contract.md)). Rows marked *not built* are plans.

The signed-in UI also sends registered read operations to `POST /v1/graphql`. This internal
interface ships with the portal. Other clients can keep using the REST paths below.
[Portal deployment and batching](../experiments/graphql/README.md) describes the request
limits, response order and per-operation errors.

| Method and path | Purpose |
|---|---|
| `GET /v1/entities?kind=&filter=<CEL>&fields=&cursor=&include=relations` | List, facet-shaped; `include=relations` adds each item's `inbound` and `outbound`, naming only entities the caller may view through fields the caller may read (D01M96X8TGAM7WXTFXRARRX1PCQ) |
| | A filter comes from a caller, so its work is bounded: `400 bad-filter` for one that could grow without limit, `422 filter-too-expensive` for one that does too much for one entity, `429 too-many-filters` with `Retry-After` for a caller with too many costly ones at once. Searches, the list of documents, their pages, tool panels, and reads whose work grows with the catalog (graphs, scorecards, campaigns, collections, `/v1/views/*`) take the same turns. It runs only on entities the caller may view. A page may hold fewer items than asked for and still have a `next_cursor` |
| `GET /v1/entities/{id}` | One entity with provenance, and its `inbound` and `outbound` filtered as `include=relations` filters them |
| `GET /v1/collections` · `/v1/collections/{name}` | Named local collection definitions with viewer-visible counts, or one collection and its visible members. Member pages accept `limit`, `after` (last member ID) and `snapshot`. |
| `GET /v1/entities/{id}/docs` · `/v1/entities/{id}/docs/{path}?operation=&source_text=` · `/v1/docs` | An entity's documents, one of them, and the entities that have any, each limited to what the caller may read, with a `status` and `date` where the document gives them ([documents.md](./design/documents.md) §3) |
| `GET /v1/search?q=&type=&kind=&entity=&limit=` | Entities, documentation pages and API operations the caller may read, best first |
| `GET /v1/entities/{id}/scorecards` | Levels and rule outcomes (facet-shaped) |
| `GET /v1/entities/{id}/panels` | The panels an entity has, by name and title. For a Group or User also those of what it owns, with `team: true` ([tool-panels.md](./design/tool-panels.md)) |
| `GET /v1/entities/{id}/panels/{panel}?fresh=` | What a tool knows about the entity: lines, and the state of each connector and key (D01MAR2918JH5W2SB8DNP1JS1DK) |
| `GET /v1/entities/{id}/workloads` | What the entity runs in Kubernetes, with when each cluster was read ([kubernetes-workloads.md](./design/kubernetes-workloads.md)) |
| `GET /v1/entities/{id}/workloads/activity?workload=` | One workload's containers with CPU and memory use, and its events, read from the cluster now and not stored (D01MAQJ18FJ068B95VXAW1ER76V) |
| `GET /v1/entities/{id}/workloads/logs?workload=&pod=` | The newest lines of a container's log, for who the rule's `logs` allows (D01MAQJ18FJ068B95VXAW1ER76V) |
| `GET /v1/entities/{id}/view` | The entity view (`seikika.com/view/v1`): owner, location, facts and each standing with its next step (facet-shaped; [entity-pages.md](./design/entity-pages.md)) |
| `POST /v1/entities/{id}/refresh` | Request a refresh; returns a command id |
| `GET /v1/commands/{id}?wait=` | Command status and the snapshot that holds its results |
| `PUT /v1/entities/{id}/native/{field}` | Native write (if the field's sources include `native`) with `If-Match` revision |
| `GET /auth/login?return_to=` · `GET /auth/callback` · `POST /auth/logout` · `GET /auth/signed-out` | Browser sign-in, when `oidc` mode has a client id, or in `github` mode |
| `GET /v1/actions?entity=` | Available actions and schemas |
| `GET /v1/actions/{name}/options/{input}?entity=&q=` | Options with labels and disabled reasons |
| `POST /v1/actions/{name}/previews` | Preview → effects, warnings, blockers, `confirm_token` |
| `POST /v1/actions/{name}/runs` | Start a run with `confirm_token` |
| `GET /v1/runs?entity=&state=` · `GET /v1/runs/{id}` · `POST /v1/runs/{id}/cancel` · `POST /v1/runs/{id}/verify` | The runs the caller may see, one with its events, and its end |
| `POST /v1/runs/{id}/approvals` | `decision` (`approve` or `reject`) and `note`. Needs a human session (D57) |
| `GET /v1/notifications?unread=&before=&limit=` · `GET /v1/notifications/unread` | The caller's inbox, newest first, and its unread count (`more` says it stopped at 100). Only what they may view. The count also has `announcement`, the banner to show or null, and `announces`, whether the caller may write one |
| `POST /v1/announcements` · `DELETE /v1/announcements/{id}` | A portal administrator tells everyone something: `title`, `body`, `link` and `until`. Answers 201 with `id` (D01MAR58W2J9DMQ1Y4KE8GQ3B1B) |
| `POST /v1/notifications/read` | Marks `notifications: [{id, revision}]` read, or unread with `read: false`; `through: <revision>` marks everything the caller sees up to it |
| `GET /v1/notifications/settings` · `POST /v1/notifications/settings` | The caller's muted connectors, and `email` where the portal sends it. A change names `mute`, `unmute` and `email`; what it leaves out stays |
| `GET /v1/audit?after=&before=&event=&outcome=&actor=&target=&since=&until=&limit=` | The audit log, for administrators and `audit.readers` (D01MB0XAJSG9ZW74CKQA48QX1SQ) |
| `GET /v1/scorecards` · `/v1/scorecards/{name}?rule=&outcome=&level=` | Scorecards with level counts and per-entity results with failing rules and evidence (D66). Supply `entity=<id>` on the named scorecard to explain that subject's eligibility. `GET /v1/entities?filter=` may read `scores['<card>']`. |
| `GET /v1/campaigns` · `/v1/campaigns/{name}` · `/v1/views/campaign/{name}` | Campaign progress over visible entities (D01M7Y11G0YZT23W26Z9D3XW68Y) |
| `GET /v1/scorecards/{name}/history` · `/v1/campaigns/{name}/history` · `/v1/entities/{id}/history` | Results by day, with Postgres; `days`, `owner`, and `rule` on a scorecard (D01MATYNC7QKF9R8R61Z5H7RN70) |
| `GET /v1/views/home` · `/v1/views/entity/{id}` · `/v1/views/scorecard/{name}` · `/v1/views/ops` | Composite, facet-shaped page views for the UI and operator bundles (D56). `kinds` on the home view counts the entities that the caller may see. The entity view says with `refreshable` whether the caller may refresh it and a connector can, and with `problem` of a source that its last read failed or was incomplete. The operations view lists under `not_set_up` whether the portal has no rule for `documentation` or for `tool-panels` |
| `GET /v1/events` (SSE), *not built* | Snapshot published, command completed and run transition events visible to the caller |
| `POST /v1/ingest` | Connector ingest (connector token) |
| `POST /v1/connectors/{name}/resync` | Reads one `kind` in full now (administrators). `accept_removals` is the largest number of records it may remove, whatever share of the kind that is. Without it, a read that leaves out nearly all of a kind removes none, and `held_removals` in `GET /v1/connectors` counts them |
| `GET /v1/connectors/{name}/commands?wait=` | Long-poll command stream (connector token) |
| `POST /v1/plans` | Remote plan (administrators). `manifest` is the candidate with its includes resolved, and `lapsed_waivers` lists the positions of its waivers that no longer hold. Answers `input_version` and the full `plan`, and 429 while another plan is computed. A CI identity for it (GitHub OIDC) is not built |
| `GET /v1/snapshot` · `/healthz` · `/readyz` · `/metrics` | Snapshot info, health, Prometheus |
| Any method on `/x/{name}/{path}` | A surface's API: core authenticates the caller and forwards to the surface with a per-request read credential ([surfaces.md](./design/surfaces.md) §3) |

Errors use RFC 9457 problem details with `code`, and for authorization failures the missing
`relation`. Pagination is cursor-based; `fields` projects.

### 7.3 MCP tools (Streamable HTTP at `/mcp`; `seikika mcp` stdio bridge)

Each `POST /mcp` carries one JSON-RPC 2.0 message as `application/json`, of at most 2 MiB.
A body that is not one gets error `-32700` (HTTP 413 past the limit, else 400). An `id` that is an
object, an array or a boolean, which includes a batch, gets `-32600`. A message without an `id` is a
notification and gets 202 with no body.

| Tool | Inputs | Returns |
|---|---|---|
| `search` | `query`, `kind?`, `limit?`, `cursor?` | Entity summaries in order of id, and where to go on |
| `get` | `id`, `fields?` | Entity (facet-shaped) with provenance and snapshot |
| `query` | `kind`, `filter` (CEL), `fields?`, `limit?`, `cursor?` | Matching entities, and where to go on |
| `catalog_collection` | `name?`, `after?`, `limit?`, `snapshot?` | List the local portal's named collections or read one page of its visible member IDs |
| `graph` | `id`, `relation?`, `direction?`, `depth?` | Neighbours |
| `owner_of` | `id` | Owner, ownership status, evidence (claim, CODEOWNERS). The `owner` field of a kind without that evidence |
| `entity_view` | `id` | The entity view as a page shows it: owner, location, facts, standings and next steps |
| `panels` | `id`, `panel` | What the portal's other tools say about an entity, such as builds, incidents and code quality |
| `workloads` | `id` | What the entity runs in Kubernetes: status, replicas, pods and problems, those that need attention first |
| `workload_activity` | `id`, `workload` | One workload now: containers with CPU and memory use, and recent events |
| `workload_logs` | `id`, `workload`, `pod`, `container?`, `previous?`, `lines?` | The newest lines of a container's log, if the caller may read logs |
| `scorecard_status` | `id`, `scorecard?` | Levels, rule outcomes, fix text and evidence for failing rules (facet-shaped) |
| `scorecard_report` | `scorecard?`, `rule?`, `outcome?`, `level?`, `entity?` | List the scorecards, read results for one scorecard, or explain one visible entity's eligibility. Supply `entity` with a scorecard name in place of the rule and level filters. |
| `result_history` | one of `scorecard`, `campaign`, `id`; `rule?`, `owner?`, `days?` | How results changed, day by day, over the entities the caller may see now; needs Postgres |
| `campaign_report` | `campaign?` | One campaign's progress and non-meeting entities; without `campaign`, every campaign (D01M7Y11G0YZT23W26Z9D3XW68Y) |
| `assessment_brief` | `id`, `rubric?` | What a coding agent judges the entity on: the portal's rubric for its kind, the entity's facts, its subject hash, the assessment file path and a template. Read-only; the agent writes the assessment (D79) |
| `explain` | `id`, `field` or `rule` | Why: sources, precedence, CEL, observed values |
| `refresh_entity` | `id` | Waits up to 45 seconds for completion, and fails if it is not complete by then; returns the new snapshot and what changed (fields, entities over the snapshot range) |
| `list_actions` | `id` | Actions available to the caller on that entity |
| `action_options` | `action`, `input`, `id` | Options with disabled reasons |
| `preview_action` | `action`, `id`, `inputs` | Effects and `confirm_token` |
| `run_action` | `action`, `id`, `inputs`, `confirm_token` | Run id; final state as an MCP task |
| `get_run` | `run` | State and timeline |
| `list_runs` | `id?`, `state?` | Runs the caller may see. There is no approval tool: approvals need an interactive sign-in (D57) |
| `list_notifications` | `all?`, `limit?`, `before?` | The caller's inbox; unread only by default. Titles and bodies are quoted, as other systems write them |
| `standard_decisions` | none | Visible standard assignments, the authenticated principal's delegated actions and case summaries with separate stance, gate and review states |
| `record_standard_decision` | `assignment`, `revision`, `subjectRevision?`, `caseId`, `eventId`, `action`, `reason`, `previous?`, `category?`, `evidence?`, `until?` | Appends a delegated decision and returns the updated case. Supply the current head for a subsequent event. Retry with the same event ID and body. A hold requires a future expiry in Unix seconds. |
| `standard_decision_history` | `caseId` | Attributed events visible to the caller. Adopter delegates and case participants can read ruling reasons. Private evidence is available to the event author and appointed reviewers. |
| promoted tools | per `mcp.promote` | Same as preview + run, specialised |

Responses default to compact Markdown with a JSON option, hard size caps and continuation cursors.
Annotations come from action metadata. Destructive actions always require the two-step
preview → run flow.

### 7.4 Connector API

Messages: [`crates/seikika-model/schema/connector-messages.schema.json`](../crates/seikika-model/schema/connector-messages.schema.json);
semantics: [connector-control.md](./design/connector-control.md). Golden conversation:
[`protocol/install-approved-app.ndjson`](../examples/reference-portal/protocol/install-approved-app.ndjson).
In-image connectors: NDJSON over stdin/stdout, started and supervised by the server (restart with
backoff). Remote connectors: `POST /v1/ingest` and the long-poll stream, authenticated with a
per-connector token scoped to its record kinds.

**v1 connectors:** `github` (repositories with admin collaborators, CODEOWNERS, apps, installations;
webhooks for repository and push events; installation visibility per Q14), `git-files`
(catalog-info.yaml), `scim` (users, groups, memberships; the revocation fast path).
The `scim` connector keeps its state in the portal ([connector-control.md](./design/connector-control.md) §11).

### 7.5 Executor protocol

Actions are commands on the connector protocol (D01M93WWPNRQ4ZACJ7HX61CPY54): messages are
[`crates/seikika-model/schema/connector-messages.schema.json`](../crates/seikika-model/schema/connector-messages.schema.json),
semantics are [action-runs.md](./design/action-runs.md) §5 and
[connector-control.md](./design/connector-control.md) §4, and the golden conversation is
[`protocol/install-approved-app.ndjson`](../examples/reference-portal/protocol/install-approved-app.ndjson).
A `connector` executor names the connector that lists the action in `capabilities.actions`. It gets
`preview` and `run` on its session, through the hub in `serve` and one process per command in a
checkout (built). A run is delivered once unless the action is annotated `idempotent`. A run that
carries on names a record it can refresh (`tracks`) and stays `dispatched` until that record's
`data.state` ends. Verification refreshes the scopes `expect.refresh` names, at verification
priority. `identity` is `{mode, principal}`: no credential travels (D01M93GXHGQVMN7Q3B32YEERTHZ).
Executor protocol v1 and the `in-image` and `http` executors were deleted. **GitHub Actions executor:** dispatch with `return_run_details` and track that
run id through the runs API; a server that returns no id falls back to the one run named for the
Seikika run, on the dispatched ref, created after the dispatch. Conclusions map to `result`, a run
that never finishes is `timed_out`, and previews come from the Seikika layer only. The dispatch
token and API are the portal's, never a child manifest's. **CI hosts** (D01M87T16JRH53YV6VVWM8PH169,
[forges.md](./design/forges.md) §4.7): a manifest declares the CI systems it starts runs on under
`ci:`, apart from `forges:`. Each is `github-actions`, `gitlab-ci`, or `http`, a service that
speaks the connector protocol over HTTP for any other CI: Seikika POSTs a `welcome` and one `run`,
`refresh` or `cancel`, and the service answers with its `register` and replies. The child's run
record is in the tracked record's `data.outputs.record`. `forges[].ci` picks the host a forge's `runner: {type: ci}`
children run on, and the default is the forge's own CI. `github-workflow` and `gitlab-pipeline`
may take their endpoint and token from a host (`ci:`) (built).

### 7.6 UI extension contract

**Built** (D01MB4YQ3Y10T6MCGN50DF3PJBF, [ui-bundles.md](./design/ui-bundles.md)): the server reads
`ui.bundles[] {name, path, entry, mounts[]}` from the portal's files and serves them. A module exports an array
of declarations: fields, layouts, blocks, entity pages, and pages at `page:<name>`. The slots `action:<name>` and
`entity-tab:<Kind>` are deprecated and do nothing. The rest of this section is the earlier outline for those two.

- A bundle is a static ES module built by the operator (any framework).
- Slots: `action:<name>` (replaces the generated form), `entity-tab:<Kind>`.
- The module exports `mount(element, ctx): { unmount(): void }`. A Web Component may be used inside;
  the contract is the function.
- `ctx` provides: `entity`, `user`, `snapshot`, `api` (typed client generated from the portal's
  OpenAPI, same-origin session), `action.options/preview/run`, `runs.watch`, `navigate`, `theme`
  (design tokens).
- Served same-origin under a strict CSP; the server enforces every permission, so a bundle can't
  widen access.
- The first-party kit is Astro + Vue on `@seikika/ui`. Browser extensions use the module contract above.

### 7.7 CLI

| Command | Purpose |
|---|---|
| `seikika init [PATH] [--yes]` | Choose first-party connectors and standards packages and write `seikika.yaml` in a new portal directory (default `.seikika`). `--yes` uses Workspace, a Markdown link scorecard, and a pinned `meta-scoring` include. Run `seikika install` to fetch the selected packages. |
| `seikika validate` | §5 validation |
| `seikika test` | `tests/*.test.yaml`, `.fga.yaml` through `Authorizer`, executor cassettes |
| `seikika plan [--local --base MANIFEST | --remote URL] [--format md|json]` | §6.4 |
| `seikika dev` | Watch, recompute over fixtures, serve API/MCP/UI locally, re-run affected tests |
| `seikika build [--image REF] [--push]` | Build the portal image |
| `seikika verify PATH [--url URL] [--sources] [--timeout SECONDS]` | Checks of a deployed portal: ready, refuses strangers, runs the manifest and access model of `PATH`, holds a catalog, no failed read, MCP tools present. `--sources` reads the connectors here once and compares every entity and field; a `read` token is then enough, and the checks that need an administrator are skipped. Exits with 1 when one fails; going back is up to the workflow that calls it |
| `seikika serve [--role all|api|worker]` | Run the server |
| `seikika push [--url URL]` | Send a portal's fixtures through the ingest API and wait for the snapshot (dev and tests) |
| `seikika derive [--out DIR]` | Recompute from fixtures; print a summary or write the reference-format outputs |
| `seikika report [--skip C] [-o md\|json\|html] [--baseline F [--update\|--ci]] [--verdict F]` | Score a repository without a server: connectors once, recompute, scorecards with evidence; a ratchet against a committed baseline (D66, [repo-portals.md](./design/repo-portals.md)); `--verdict` writes the outcome as JSON for any CI system (D96) |
| `seikika scorecard [NAME] [--rule R]` · `seikika scorecard NAME --entity ID` | Read scorecard results or explain a visible subject's eligibility (MCP `scorecard_report`). |
| `seikika campaign [NAME]` | One campaign's progress and gaps (MCP `campaign_report`) |
| `seikika assess brief ID` / `assess check` / `assess submit FILE` | Brief a coding agent on an entity (MCP `assessment_brief`), validate a portal's `assessments/`, or push an assessment to a server (D79) |
| `seikika install [PORTAL] [--frozen]` | Download released executable connectors (`package: github:owner/repo[/app]@version`) for this platform, verify them against `seikika.lock` (pinning new ones), and unpack them into the cache (D90) |
| `seikika doctor [PORTAL] [--mise]` | Check every in-image connector resolves and finds its prerequisites (a runner job's `check` command), and every declared `tools:` entry is at its pinned version; `--mise` prints the mise config that installs them (D90) |
| `include: [{package: <dir or github:owner/repo[/subdir]@ref>, with: {...}}]` | A package (D89): fragments merged with typed parameters (`${param:name}`; parameters with `tighten` may only move that way); git packages are cloned by `seikika install` (semver tag `v…`, branch, or commit SHA) and pinned in `seikika.lock` ([package identity](./reference/package-identity.md)), checked on every load |
| `seikika describe` | Print Seikika's own CLI commands and MCP tools as connector records (contract snapshots; Seikika for Seikika, D65) |
| `seikika token create --user U` | Create a personal access token (printed once) |
| `seikika token list`, `seikika token revoke ID...\|--user U` | List stored tokens by ID, and revoke them from the next request on |
| `seikika get|query|search|graph|owner|explain|score|refresh|actions` | Read commands, each calling the MCP tool of the same purpose (`-o md|json|yaml`) |
| `seikika notifications [--all] [--limit N]` | The caller's inbox (MCP `list_notifications`) |
| `seikika collection [NAME]` | List named collections or read a collection's members from the served portal. Use `--limit`, `--after` and `--snapshot` for pagination. |
| `seikika mcp` | Stdio MCP server bridging to a portal's `/mcp` (for agent harnesses) |
| `seikika validate <portal> --tree` / `seikika report <portal> --tree` | Validate the declared local component manifests and fixtures, or build their offline publication bottom-up. Outputs snapshot JSON, HTML or a web directory. See [component portals](./design/component-portals.md). |
| `seikika run [<action>] [--entity ID] [-i k=v] [--confirm TOKEN \| --yes] [--verify ID] [--runs] [--wait] [--approve\|--reject ID] [--url URL]` | Actions: list, preview, run, approve and verify in a checkout (a parent's holds approvals), or with `--url` on a served portal (federated-actions §6.4) |
| `seikika connector refresh|resync|test` | Connector operations and the conformance kit |
| `seikika login` | OIDC device flow or PAT |

## 8. Data model (Postgres)

Migrations are expand/contract only. Tables (schema `seikika`):

| Table | Key | Contents |
|---|---|---|
| `input_versions` | `version` (sequence) | Committed batch metadata: connector, counts, command id, time |
| `raw_records` | `(connector, kind, external_id)` | Latest `data`, `observed_at`, `version`, `deleted` |
| `native_values` | `(entity_id, field, revision)` | Value, author, reason, time; latest revision wins |
| `connector_control` | `portal` | The lease that names the instance leading connector control, its term and the state's revision ([D01MAP5TP17954JK72MGCES2FCJ](decisions/D01MAP5TP17954JK72MGCES2FCJ.md)) |
| `connector_state` | `(portal, connector)` | One document per connector: registration, queue, deliveries, cursors, last and failed reads |
| `connector_commands` | `(portal, id)` | One document per command; finished ones are kept for 24 hours |
| `connector_calls` | `id` | Requests other instances pass to the leader, and its replies |
| `snapshots` | `snapshot_id` | Input version, manifest hash, published at, summary counts, diagnostics |
| `derived_tuples` | `(object, relation, subject)` | Current tuples, written as deltas by the leader |
| `runs` | `run_id` | Action, entity, inputs, requester, state, confirm token hash, executor run id, timeline |
| `spent_tokens` | `token` | Confirmation tokens already spent and when they were issued, committed with the run they admitted |
| `notifications` | `id` (digest of portal, sender and key) | One addressed message with its revision; never copied per person |
| `notification_reads` | `(id, reader)` | The revision each reader has read |
| `notification_settings` | `(portal, reader)` | Muted senders, and whether to email this person |
| `notification_channels` | `(portal, channel)` | How far email and each webhook have read the inbox |
| `notification_deliveries` | `(id, revision, channel, reader)` | One message to one person on one channel: its state, attempts and last problem |
| `audit` | `seq` | Who did what, to what and with what result: every sign-in, change, action and refusal ([audit-log.md](./design/audit-log.md)) |

<a id="81-durable-workflow-tables"></a>

### 8.1 Run records and leases

Seikika durably records runs and fences their owners; it does not durably execute multi-step
workflows ([D01M938EYJJEDCA61SXAB3YS1F7](./decisions/D01M938EYJJEDCA61SXAB3YS1F7.md), superseding D22 and D39). Long, multi-step or retrying work belongs to the executor
(CI, an `http` service, or an engine such as Temporal behind it).

| Concern | Implementation |
|---|---|
| Admission | A run and its spent token are inserted in one transaction before dispatch, so one token admits one run across instances |
| Ownership | Each transition takes a Postgres advisory lock on the run id (`try_run_lease`) and writes through the connection that holds it; losing the connection fences the owner |
| Approval waits | The run stays `awaiting_approval` in `seikika.runs`, on no timer. Each approval takes the lease and records its decision; the final one re-checks the run against the current definition, effects and approvers, then moves it on or fails it as stale |
| Detached work | `github-workflow` and `gitlab-pipeline` runs, and a `connector` run that completes with `tracks`, stay `dispatched`; the reconcile loop (every 10 s) polls them (a refresh of the tracked record, or the CI API) until a result or the deadline |
| Interruption | Any other run in flight that a restart or a dead owner cut off, including one confirmed or approved but not yet dispatched, is failed with its effect unknown and is never replayed; a person or agent checks the target and runs the action again |
| Idempotency | Protocol executors receive `idempotency_key` (action, entity and run id); `command` executors receive the run id as `SEIKIKA_RUN_ID`, and `github-workflow` as the `seikika_run` input. An executor that retries deduplicates on it |

[`scripts/action-durability-acceptance.py`](../scripts/action-durability-acceptance.py) checks
admission, concurrent approvals, interruption and revision fences against two instances sharing one
database. The DBOS-compatible schema in
[`experiments/durable-schema`](../experiments/durable-schema/README.md) is archived as a rejected
option.

### 8.2 OpenFGA tables

OpenFGA uses its own schema with its Postgres datastore; its `tuple` table is replaced by a view over
`seikika.derived_tuples` (the critique's §7.2 experiment). OpenFGA's write API is never used. A read
takes a check's answer from its snapshot's own tuples when they settle it, and from OpenFGA otherwise
(D01MAP3HSZ6WC7N5ZJVVH3G7HJ1).

**Multiple instances:** every instance recomputes in memory from the same snapshot (deterministic, P1).
One instance, holding a Postgres advisory lock, publishes `snapshots` rows and the tuple delta. Any
instance can admit and reconcile action runs under the per-run lease (§8.1). One
instance leads connector control under a fenced lease, and another takes over when it stops
([connector-control.md](./design/connector-control.md) §9, D01MAP5TP17954JK72MGCES2FCJ).

## 9. Authentication and authorization

- **Authn:** in order: identity-aware-proxy JWT (`x-goog-iap-jwt-assertion`, `Cf-Access-Jwt-Assertion`,
  audience checked), OIDC session (UI) or bearer token (API/MCP via MCP OAuth 2.1), PAT (CLI, headless
  agents), connector tokens, CI OIDC tokens (plan only). Users map to `user:<login>` through IdP data.
  A stored PAT belongs to the person who had its name, not to the name (D01MAVBKXR0FX4RNFQEKM00JR34).
- **Authz:** every read and action goes through one service layer that calls `Authorizer`. Summaries
  need `can_view`; facets per §6.5; actions need their `permission` on the target entity; refresh needs
  `can_refresh`. Denials return the missing relation.
- **Revocation:** a SCIM membership removal is ingested, recomputed and published within 60 s
  (P7).
- **Agents:** an agent acts as a user (OAuth or PAT); agent ceilings stay open (Q7).
- **Surface credentials (D01M96X8TGAM7WXTFXRARRX1PCQ):** core mints a `tbs_` bearer for each request
  it forwards to a surface. It reads as that request's caller with the `read` scope (`GET`/`HEAD` on
  `/v1/*` but connector commands, `POST /v1/entities/{id}/refresh`, and the MCP tools that make only
  such requests) and is revoked when the
  response ends. It is accepted in every auth mode and never leaves the server's host.
- **Facet rules as implemented in M3 (D60):** a field facet named `public` (or none) needs `can_view`;
  `operator` needs portal `admin`; any other name (e.g. `contact`) is owner-only and needs
  `can_view_details`. Kinds the OpenFGA model doesn't define are visible to every signed-in user
  (public by default) and their owner-only facets to portal admins. Filters are evaluated over the
  shaped entity, so they can't probe hidden values. Native writes need `can_edit` (if the model
  defines it) or portal `admin`.
- **M4 implementation notes (D61, D62):** MCP is Seikika's own JSON-RPC handler at `/mcp` (plain
  JSON responses over Streamable HTTP; no SSE streams or MCP tasks yet), whose tools call the REST
  handlers in-process. With Postgres, connector commands and cursors outlive an
  instance (D01MAP5TP17954JK72MGCES2FCJ). Without it a restart forgets them, a waiting requester sees
  its command as unknown and retries, and initial sync and the freshness loop re-derive background work. The UI polls `/v1/snapshot` every 10 s for "newer data" instead of the `/v1/events`
  SSE stream, which isn't built yet. The Astro and Vue UI shares components and Storybook stories with the published report. The stdio conformance kit applies to in-image connectors; the
  push-only SCIM connector is checked end to end by `scripts/m4-acceptance.sh`.
- **Browser sign-in:** an identity-aware proxy, or `oidc` mode with a client id, which runs the
  authorization-code flow with PKCE and keeps a server-side session (D01MAP487Y245V9DAXKZNEXCKNY,
  [browser-sign-in.md](./design/browser-sign-in.md)). `github` mode does the same with GitHub.com
  accounts (D01MAP987FEWP484WMBDM9Q7YC3). `oidc` mode verifies bearer JWTs (API, MCP) when
  an audience and key set are configured. A change made with a session needs the `x-seikika-csrf` header.
- **Approvals are human-only in v1 (D57):** approval decisions require an interactive session (proxy
  or OIDC), not a PAT or MCP token, and aren't exposed as MCP tools.

## 10. Deployment, configuration and operations

### 10.1 Image

`FROM ghcr.io/seikika/seikika:<version>` plus `/portal/seikika.yaml`, `authz/`, UI bundle
`dist/` directories and connector binaries (reference [`Dockerfile`](../examples/reference-portal/Dockerfile)).
The base image contains `seikika` and the pinned OpenFGA binary.

### 10.2 Runtime configuration (environment)

| Variable | Meaning |
|---|---|
| `DATABASE_URL` | Postgres (Cloud SQL via connector or private IP) |
| `SEIKIKA_MANIFEST` | Manifest path (default `/portal/seikika.yaml`) |
| `SEIKIKA_PUBLIC_URL` | External URL (OAuth, links in email and webhooks) |
| `SEIKIKA_NOTIFY_INTERNAL` | Internal receivers that notification webhooks may reach, as `host:port`, separated by commas |
| `SEIKIKA_AUTH_MODE` | `iap-google`, `cloudflare-access`, `oidc`, `github` (browser sign-in with GitHub.com accounts), `token` (personal access tokens only), `dev` (trusts `x-seikika-user`). Unset: `dev` when the server binds loopback, otherwise `token`, so the image (`PORT` binds `0.0.0.0`) never trusts a header unless told to. Explicit `dev` off loopback also needs `SEIKIKA_ALLOW_DEV_AUTH_OFF_LOOPBACK`, or the server refuses to start (D01M885TA0R4HCZTVDSG9F0PHDQ) |
| `SEIKIKA_ALLOW_DEV_AUTH_OFF_LOOPBACK` | `1`, `true` or `yes` acknowledges `SEIKIKA_AUTH_MODE=dev` on a non-loopback address. Without it, `serve` exits 2. Unset, `dev` still works on loopback (D01M885TA0R4HCZTVDSG9F0PHDQ) |
| `SEIKIKA_CONNECTOR_CONFINEMENT` | `best-effort` (the default, including unset or empty) or `required`. Where the host has Landlock, in-image connectors start confined either way. Without it, `best-effort` starts them unconfined and says so in `/readyz`, `/v1/connectors`, field explain and `seikika doctor`; `required` refuses to start them. Any other value makes `serve` exit 2 (D01M88668MR8K559A1NYSNQQTX0) |
| `SEIKIKA_CONNECTOR_FILES` | `protected` keeps the server's state, and changes to the portal, from in-image connectors, where the host has Linux 6.2 or later. `open` leaves them every file. Unset or empty: `open` in `dev` mode, otherwise `protected`. Any other value makes `serve` exit 2 (D01MAVCMZV9QFG9XKZ88JNXP4YN) |
| `SEIKIKA_AUTHZ_CHECKS` | `snapshot` (the default, including unset or empty) answers a permission check from the snapshot's own tuples when they settle it, and asks OpenFGA otherwise. `verify` serves OpenFGA's answers and logs an error where the tuples would have differed. `openfga` asks OpenFGA every check. Any other value makes `serve` exit 2 (D01MAP3HSZ6WC7N5ZJVVH3G7HJ1) |
| `SEIKIKA_POLICY_CHANGES` | `new` (the default, including unset or empty) lets a policy that the database never served replace the one it serves. `approved` makes every change wait for `SEIKIKA_REPLACES_POLICY`. Any other value makes `serve` exit 2 (D01MATQ2K6AEKJG40KF302TC2YC) |
| `SEIKIKA_REPLACES_POLICY` | The digest of the active policy, to approve its replacement by one that the database served before |
| `SEIKIKA_OIDC_CLIENT_ID` · `SEIKIKA_OIDC_CLIENT_SECRET` | With `SEIKIKA_AUTH_MODE=oidc`, `SEIKIKA_ISSUER` and `SEIKIKA_PUBLIC_URL`, turn on browser sign-in. Leave the secret unset for a public client |
| `SEIKIKA_GITHUB_CLIENT_ID` · `SEIKIKA_GITHUB_CLIENT_SECRET` | Required with `SEIKIKA_AUTH_MODE=github`, beside `SEIKIKA_PUBLIC_URL`. A person is the `User` whose `externalIds` hold `github-id:<number>` or `github-node-id:<node id>` |
| `SEIKIKA_OIDC_SCOPES` · `SEIKIKA_SESSION_TTL` | Scopes asked for besides `openid` (default `email profile`) and how long a session lasts (default `12h`, from `5m` to `30d`) |
| `SEIKIKA_SECRET_<NAME>` | Env backend for `${secret:…}` (uppercase, `-` → `_`) |
| `SEIKIKA_SECRETS_DIR` | Refused: Seikika reads no secret from a file, which every connector could read (D01M8VTR44WHRZXHKDKCWYZ7JP0). Use `SEIKIKA_SECRET_<NAME>` or a secret manager |
| `SEIKIKA_SECRETS_CONFIG` | JSON/YAML path (or inline JSON) listing backends: env, file, Vault KV, AWS/GCP/Azure secret managers, plus logical→provider maps ([secret-vault.md](./design/secret-vault.md)) |
| `SEIKIKA_SECRETS_REQUIRED` | When `1`/`true`, fail if a `${secret:…}` cannot be resolved (default: omit key + warn) |
| `SEIKIKA_ROLE` | `all` (default), `api`, `worker` |
| `SEIKIKA_SURFACES` | `off` starts no surface; their routes answer 503 |

### 10.3 Cloud Run reference settings

One service, instance-based billing, minimum instances ≥ 1, 1–2 vCPU and ≥ 1 GiB per instance at the
reference scale, startup probe on `/readyz` (ready after the first recompute and OpenFGA start).
Webhooks and MCP share the service URL.

### 10.4 Budgets (checked in CI)

| Measure | Budget | Evidence |
|---|---|---|
| Full recompute, 100k entities / 2M relations / 100 rules, 4 vCPU | ≤ 10 s (the prototype measured ~3 s; the pipeline measures 4.8–4.9 s, and 8.0 s on 2 vCPU, after the scale fixes, 8.0–8.6 s before; see the [scale profile](./research-log/2026-11-20-scale-profile.md)). Each push is gated on instruction counts (`scripts/scale-gate.py`), and the budget is timed weekly on 4 vCPU (`scale-slo.yml`) | [technology-critique.md](./technology-critique.md) §7.1 |
| Webhook → visible | p95 ≤ 60 s | plan §6.6 |
| Check latency (OpenFGA over the view) | p95 ≤ 10 ms in-container | critique §7.2 (2.4 ms p50 over HTTP) |
| Seikika preview | p95 ≤ 150 ms | [frontend.md](./design/frontend.md) §6 |
| Cold start to ready (reference portal) | ≤ 15 s | — (measure in M6) |

### 10.5 Observability

OTel traces and logs via `seikika-telemetry` (init before listeners; honour `OTEL_*`); Prometheus
`/metrics` from the same catalog: `seikika_recompute_seconds`, `seikika_snapshot_lag_seconds`
(how long an input has waited to be published; `seikika_snapshot_age_seconds` is the time since the last
publication), `seikika_publication_failures_total`, `seikika_audit_lost_total`, `seikika_http_request_seconds{method,route,status}`,
`seikika_postgres_connections{state}`, `seikika_ingest_records_total`,
`seikika_command_duration_seconds{status}`, `seikika_run_transitions_total{state}`,
`seikika_authz_checks_total{decision}`, `seikika_mcp_tool_calls_total{tool}`,
`seikika_graphql_operations_total{operation,outcome}`. Analytics sinks are
deferred beyond `none`/`otlp` (D6 keeps PostHog as a later reference sink). See
[observability.md](./design/observability.md).

## 11. Acceptance and testing

### 11.1 Acceptance

The scenarios A1–A12 in the [reference portal README](../examples/reference-portal/README.md#acceptance-scenarios-with-the-seikika-binary),
plus every milestone exit in §3.

### 11.2 Test formats

- `tests/*.test.yaml`: `name` + `assert[] {name, expect}`; `expect` is CEL with `entity(id)`,
  `score(scorecard, id)`, `options(action, id)`, `orphans()` and `diagnostics()`. The last
  returns the snapshot's derivation findings with their code, location and message. `seikika test` evaluates them
  against the fixtures listed by the portal (default `fixtures/`). The same file may hold
  `runs[] {name, action, entity?, as?, inputs, approve[], rejectPush?, expect {state, files?,
  refused?, error?}}`: action cases, each run through the real lifecycle in a scratch copy of the
  repository and its base ([federated-actions.md](./design/federated-actions.md) §6.5). A file's
  `defaults` holds case fields every case starts from; a case's `inputs` merge into its inputs.
- `authz/*.fga.yaml`: OpenFGA's test format, with tuples taken from the derived output.
- Executor cassettes: recorded HTTP interactions per executor test.

#### Independent fixture sets

List each suite in the manifest's existing `tests` array. A CEL suite can select
a named inventory at the top level of its test file.

```yaml
name: Checkout with an open decision
fixtureSet: silver
assert:
  - name: Review completed with a finding
    expect: score('repo-adoption', 'portal:healthy').level == 'silver'
```

The example reads only `fixture-sets/silver/fixtures/` under the portal root.
Use the usual connector NDJSON files and optional `native.json`. Each set starts
with an empty store and uses the portal's manifest. Suites that select the same
set share its immutable snapshot. The default `fixtures/` remains the source
for suites without a selector and for `report --fixtures`. Action runs and
authorization tests keep their existing inputs.

Select a directory with ASCII letters, digits, hyphens and underscores.
`validate` checks each selected set once. Missing directories, symlinks,
malformed connector messages and mixing a selector with `runs` fail validation.
`test` labels results by set. In `describe scorecards`, a passing named set adds
the actual level and rule outcomes for each entity and card identified by a
verified score assertion, once per pair. A failed set adds no score evidence.
Entity and connector populations still describe the default inventory. Package
consumers receive the same evidence subject to the existing definition checks.

### 11.3 Properties (named, each with a test)

| # | Property |
|---|---|
| P1 | Determinism: the same manifest and inputs produce byte-identical derived output |
| P2 | Equivalence: Rust pipeline output equals `tools/reference.py` output on the reference portal and on generated portals |
| P3 | Precedence: a field's value always comes from the first listed source that has one; provenance names it |
| P4 | Authority: no owner tuple exists for an `unverified` or `none` ownership |
| P5 | No implicit deletes from scoped refreshes; resync deletes respect the safety valves |
| P6 | Facets: no response contains a field the caller lacks the relation for, unless `authz.readers` names a group of theirs for it |
| P7 | Revocation: a membership removal is enforced within 60 s |
| P8 | Read-your-writes: a read with `min_snapshot` ≥ a command's result snapshot reflects it |
| P9 | A run never reaches `succeeded` unless its postcondition held at a snapshot after the executor result |
| P10 | A run never dispatches without a valid, unexpired confirm token matching the current preview |
| P11 | Required approvals always precede dispatch; permission and preconditions are re-checked at dispatch |
| P12 | A crash between any two run steps causes no automatic replay and no duplicate external effect from Seikika; an interrupted dispatch fails with its effect unknown, and executors receive an idempotency key |
| P13 | OpenFGA over the tuple view agrees with the SQL permission view (differential, critique §7.2) |

## 12. Open questions and the default to use meanwhile

| Q | Default until decided |
|---|---|
| Q1 licence | No licence field anywhere; don't publish packages |
| Q7 agent ceilings | Agents act as users only |
| Q8 GitHub API details | Path confirmed (§7.5); token types verified in the sandbox spike before M5 |
| Q11 OpenFGA packaging | Co-process |
| Q12 executor isolation | Separate Unix user + declared secrets only |
| Q13 Cloud Run | One service, min instances 1 (2 or more for availability), instance-based billing |
| Q14 seeing other apps' installations | Read-back through the acting user's token; mark runs `unverified` when nothing can observe the effect |

## Sources

All decisions: [decisions.md](./decisions/README.md). Measurements: [technology-critique.md](./technology-critique.md)
§7 and [experiments/](../experiments/README.md). Reference portal and its validation:
[examples/reference-portal](../examples/reference-portal/README.md),
[research-log/](./research-log/README.md). GitHub endpoints: `github/rest-api-description` at `c9c95fe`
(see [examples/approved-github-apps.md](./examples/approved-github-apps.md) §2.6).

### Lifecycle assessment plans

`seikika lifecycle plan --at STAGE --portal DIR` evaluates the lifecycle assignments on scorecards and rubrics. The JSON output identifies the snapshot, the staged tree for pre-commit, rule results, criterion freshness, recorded verdicts and the gate decision. Package and portal authors use the same manifest fields. See the [operator guide](../npm/site/src/content/docs/operators/assessments.md#require-a-judgment-at-a-lifecycle-stage).
