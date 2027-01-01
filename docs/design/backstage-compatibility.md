# Radical Compatibility with Backstage: Federation as Connectors, One Warehouse, Adapters Both Ways

*Status: §4 is built: the `backstage` connector, the `backstage` package and map rules over every
entry of a connector (D01M96RQE7Z3Y49AQTJZNDGBAZ7), checked in CI by
`scripts/backstage-acceptance.sh` (§4.5). §7 is built as the `backstage` surface
(D01M96X8TGAM7WXTFXRARRX1PCQ, [surfaces.md](./surfaces.md)), checked by the same script. §5 and §6
remain proposals with working proofs of concept (D01M96M10XSZJYC4C76G674BR14 takes the direction;
§9 lists what is still to decide). This is the top-down end of the focus
(D01M80Y0XEK069GD08VCCNF0WB8): the central portal over deployments it does not own. It is about
the box (how federation carries and remembers data, and the compatibility surface it offers) and
about tools: the Backstage catalog connector, the publication connector and the two adapters are
standalone tools that work when taken out of the box ([seikika-and-tools.md](./seikika-and-tools.md)).
It serves the operator SDLC (one manifest over several Backstage deployments), the package author
SDLC (connectors and adapters are packages) and the user SDLC (apps written against Backstage's
catalog client). The harness is [experiments/backstage-compat](../../experiments/backstage-compat/README.md). Moving one public
catalog from Backstage to a Seikika portal is tested in
[experiments/backstage-migration](../../experiments/backstage-migration/README.md).*

---

## 1. Conclusion

Be a drop-in for Backstage where Backstage itself is stable, and nowhere else. Over the last 24
months Backstage's data and wire contracts barely moved, while its TypeScript extension APIs broke
54 times. So Seikika should read and serve the **entity envelope**, the **Catalog REST API** and the
**EntityProvider** seam, and never promise to load Backstage plugins.

| Question | Answer | Proof (all pass) |
|---|---|---|
| Can one Seikika portal unify three Backstage deployments from different companies? | Yes, with **no federation feature at all**: each deployment is one connector entry of one Backstage catalog connector, and identity, merges, precedence and aliases are ordinary map rules | 3 real Backstage 4.0.6 catalogs, 8/8 claims (§4) |
| Should federation and connectors be one mechanism? | Yes. A federated child, Backstage or Seikika, is a connector entry. Its freshness, precedence label, scoped refresh and outage behavior come from the connector runtime. The federation-only config (`reportSources`, `catalogAliases`, `terms`) becomes a publication connector plus map rules | The publication connector reads a 13-portal tree as 475 records (§4.3) |
| Does each federation layer multiply the data? | Yes, today: nested copies reach **4.76×** the leaves' bytes at depth 3. A content-addressed warehouse that every layer writes to holds **0.53×**, and a change at a leaf costs **35.9 KB** instead of 3.3 MB | 40 real portal reports, depth 1–3 (§5) |
| Can Backstage connectors run in Seikika, and Seikika connectors in Backstage? | Yes, both, unmodified. Backstage's PuppetDB provider passes Seikika's connector conformance kit (12/12); Seikika's Rust git-files binary and the publication connector feed a Backstage catalog as entity providers | 5/5 claims (§6) |
| Can apps written for Backstage read a Seikika portal? | Yes, for reads. Backstage's own `CatalogClient` reads a Seikika portal through a small shim, and every entity passes Backstage's own entity policies and kind validators. Writes are refused with 501, not faked | 12/12 claims, with a real Backstage as a control (§7) |

**Recommendations, in order:**

1. **Make a federated child a connector entry** (§4). Ship `backstage-catalog` and
   `seikika-publication` as first-party connectors. Retire `federation.reportSources` into the
   publication connector and `catalogAliases` into map rules, once map rules can read `policy` and
   one rule can map several connector entries (§4.4).
2. **Serve the Catalog REST API read-only, outside core** (§7). Built as the `backstage` surface: a
   supervised program behind `/x/backstage/` that reads `/v1` as each caller
   (D01M96X8TGAM7WXTFXRARRX1PCQ). Version it by Backstage's OpenAPI spec, not by Backstage
   releases.
3. **Ship both adapters as packages, not core** (§6): the provider host that runs Backstage entity
   providers as a connector, and the Backstage backend module that runs Seikika connectors as
   providers.
4. **Design publications v2 around content addressing** (§5) within one trust domain, and keep
   one copy per boundary between companies. The warehouse is the shape; a shared Postgres or
   bucket is the store.

---

## 2. What Backstage keeps stable, measured

`surface_churn.py` reads the CHANGELOG of each Backstage package as published to npm, skips
pre-releases, dates each release with `npm view <pkg> time`, and counts `**BREAKING…**` entries
since 2024-12-01. Packages are grouped by the contract they carry.

| Layer | Packages | Stable releases | Breaking entries | Examples |
|---|---|---|---|---|
| Data: the entity envelope, `app-config` | `catalog-model`, `config` | 22 | **0** | — |
| Wire: the Catalog REST API (client) | `catalog-client` | 17 | **1** | `Location.entityRef` became required for producers (1.15.0) |
| Implementation: the catalog backend and service defaults | `plugin-catalog-backend`, `backend-defaults` | 52 | 17 | by-query ordering excludes entities without the order field (3.7.0); `relations[].target` removed (4.0.0) |
| Extension: plugin APIs, front and back | 10 packages | 204 | **54** | `frontend-plugin-api` alone: 38 breaking in 24 releases |

Two of the implementation breaks change what a client sees on the wire, so the honest count for
the REST API is three changes in 24 months, each additive for consumers or narrowing an edge
case. The EntityProvider seam (`getProviderName`, `connect`, `applyMutation` with `full` or
`delta`, `refresh`) has not broken since 2022; only `refresh` was added.

This matches the claim the request started from. Backstage's breakage is in what is customizable
(plugins, extension points, frontend systems), not in what it stores or serves. A tool that is
compatible with Backstage's data and wire, and refuses to be compatible with its plugin API,
inherits the stable part and none of the churn.

## 3. Where to be compatible

| Surface | Seikika's stance | Why |
|---|---|---|
| `catalog-info.yaml` (envelope) | **Read** (git-files already does) and **write** (§7) | 0 breaking changes; every Backstage adopter has these files |
| Catalog REST API | **Read** from Backstage (§4) and **serve** reads (§7) | One wire break for consumers; Backstage's own client is generated from its OpenAPI spec |
| EntityProvider | **Host** Backstage providers (§6.1) and **be** one (§6.2) | Unchanged seam; it is where Backstage's integrations live |
| Processors, Location entities | Not hosted | git-files follows a `Location` within its repository (§4.6) |
| Kubernetes plugin annotations | **Read**: `kubernetes-id`, `kubernetes-label-selector`, `kubernetes-namespace` and `kubernetes-cluster` select a component's workloads ([kubernetes-workloads.md](./kubernetes-workloads.md)) | The catalog stays as it is. Events, CPU and memory show too, and logs once the operator allows them; the plugin's proxy and shell are not provided |
| Annotations of ten tools' plugins | **Read**: GitHub, GitLab, Azure DevOps, Jenkins, Argo CD, SonarQube, PagerDuty, Sentry, Jira and Grafana, and GitHub's security alerts, by one [package](../../packages/tools/README.md) each ([tool-panels.md](./tool-panels.md)) | The catalog stays as it is, and the plugins' code does not run. Forms with an instance's name, a list or a selector are not read |
| Tech Radar's JSON, `backstage.io/adr-location` | **Read**, as entities and as documents ([tool-panels.md](./tool-panels.md), [documents.md](./documents.md)) | The files stay as they are |
| Frontend and backend plugin APIs | **Never** | 54 breaking entries; compatibility here is a treadmill |
| TechDocs folders, API definitions | **Read**: `mkdocs.yml`, its Markdown and `spec.definition`, without running MkDocs ([documents.md](./documents.md)) | The files stay as they are; plugins' output is lost |
| Software templates | **Run**, by the GitHub and GitLab connectors: Backstage's own expression engine, the built-in file steps, and the steps for GitHub, GitLab, Gitea, Argo CD and Kubernetes ([D01MATG6XBJJGQCJ3Y4W6Y1CK6H](../decisions/D01MATG6XBJJGQCJ3Y4W6Y1CK6H.md), [D01MATXQKD684S66DM0E1H571AW](../decisions/D01MATXQKD684S66DM0E1H571AW.md)) | The files stay as they are. `experiments/backstage-templates` compares the result with Backstage's |
| Custom scaffolder actions, TechDocs builds | Not now | Extension APIs; an operator maps a custom step to a workflow or leaves it out |

A drop-in replacement here means: the files stay, the integrations (providers) run, and the apps
that read the catalog keep working. It does not mean a Backstage app shell.

## 4. Federation as connectors

### 4.1 Three companies, one manifest

`portal/seikika.yaml` declares three connector entries, `acme`, `globex` and `initech`, each the
same executable (`connectors/backstage-catalog.mjs`) with its own URL and token. The connector
reads `/api/catalog/entities/by-query` with a cursor, emits one record per entity with external
id `backstage:<deployment>/<namespace>/<name>`, and answers a refresh by id from `by-name`. Group
records carry their members' emails, so the portal can join people across deployments.

Each entry has its own snapshot, freshness and precedence label (`connector:acme`), so the parts
federation needs come from the connector runtime:

| Federation need | Where it came from in the demo |
|---|---|
| The same repository in two deployments is one entity | Map rule: id from the `github.com/project-slug` annotation, else `<deployment>/<name>` |
| One name in two deployments for two things stays two | The same rule: `payments` has different slugs in Acme and Globex |
| The acquirer wins a conflict | `sources: [connector:acme, connector:globex, …]` precedence |
| One person in two deployments is one user | Map rule: `'user:' + email` |
| An alias between companies | A CEL map literal in the Component rule (§4.4: it should be `policy`) |
| A child that goes down is stale, not deleted | The connector's last snapshot stays; the other entries are untouched |
| Refresh one entity now | `refresh: {component: [external_ids]}` → `by-name` on the one deployment |

Measured on three Backstage 4.0.6 catalog backends (`results/federation.json`):

| Claim | Result |
|---|---|
| Seven Backstage components become six Seikika components | pass |
| Acme `design-system` + Globex `shared-ui` (same slug) → one component | pass |
| Two `payments` components (different slugs) stay two | pass |
| Owner conflict resolved by precedence: `group:acme/platform` over Globex's `group:globex/web` | pass |
| Jun (Acme) and J. Park (Globex) are one user, a member of teams in both companies | pass |
| Initech's `acme-identity` API, aliased, gives Acme's `identity` API a cross-company consumer | pass |
| A refresh by id re-reads one entity from Backstage | pass, 0.6 s |
| Globex stops: its entities stay, Acme's and Initech's are untouched | pass |

`seikika connector test` runs the conformance kit on the Backstage catalog connector: 21 passed.
The full report over three deployments takes 0.55 s.

### 4.2 What this unifies

Today a parent reads a child through `federation.reportSources` and joins its records with
`catalogAliases` and `terms` ([federation.md](./federation.md) §4,
[federation-inventory.md](./federation-inventory.md)). Each of those is a connector concept under
another name:

| Federation config today | As a connector |
|---|---|
| `reportSources[]` (path, git, url, command) | One entry of a `seikika-publication` connector per child |
| Source-qualified paths | The entry's name in the external id and the precedence label |
| `catalogAliases` | Map rules over the publication records |
| `terms` | A map rule that renames kinds and fields; or a shared package both sides include |
| Freshness, `maxStaleness`, refusing a rewind | Connector freshness policy; the publication's epoch and version check moves into the connector |
| A child's outage | A failed scan keeps the last snapshot (the connector runtime already does) |

Federation option B in [federation.md](./federation.md) §4 (a child pushing records as connector
`child:<repo>`) is the push form of the same idea; this is the pull form, with the child's
publication as the source.

### 4.3 Seikika children through the same door

`connectors/seikika-publication.mjs` reads a `report.json` (a path) or `/v1/views/report` (a
URL and token) and emits one `entity` record per child entity, with its fields, its level on each
scorecard, its provenance and `asOf`. Nested children are flattened with their path. The
13-portal tree from §5 reads as 475 records. The same connector feeds Backstage in §6.2, so a
Seikika child can be federated into either kind of parent.

### 4.4 Gaps found

| Gap | Effect in the demo | Proposal |
|---|---|---|
| Map rules cannot read `policy` | The alias table is a CEL literal repeated in a rule | Done: map rules read `policy` (D01M96RQE7Z3Y49AQTJZNDGBAZ7) |
| A map rule has one `from:` | Three near-identical rules per kind, held together with YAML anchors | Done: `from: '*/<record kind>'` and `connector:*` (D01M96RQE7Z3Y49AQTJZNDGBAZ7) |
| A relative `package:` resolves against the working directory | The demo must run from the experiment root | Resolve against the manifest's directory |
| `entity.system != null` on an absent field is unknown, not false | A component with no system scored silver until rewritten with `has()` | Lint the pattern, or say so in `explain` |
| `explain --field` shows the winning claim, not the losing ones | The owner conflict was checked by reading two connectors' records | Show every claim and why it lost |

### 4.5 What is built

| Part | Where | What it decides |
|---|---|---|
| Connector | [`crates/seikika-connector-backstage`](../../crates/seikika-connector-backstage/README.md), `builtin:backstage` | Reads `/api/catalog/entities/by-query` with Backstage's cursor and `/entities/by-name/…` for a refresh. Read-only, no Backstage code |
| Package | [`packages/backstage`](../../packages/backstage/README.md) | Maps every entry into `Domain`, `System`, `Component`, `API`, `Resource` and binds `Group` and `User` |
| Example | [`examples/backstage-federation`](../../examples/backstage-federation/README.md) | Three deployments, two reviewed aliases, one scorecard |
| Acceptance | `scripts/backstage-acceptance.sh`, CI's `acceptance:backstage` | A live read through three stand-ins scores as the fixtures do and yields exactly the expected 19 entities; an outage names the deployment |

Choices the proofs of concept did not settle:

- **A record kind per Backstage kind** (`backstage-component`, `backstage-api`, …), not one
  `backstage-entity`. A map rule maps every record of its kind, so one record kind for all
  entities would make every Seikika kind read every entity. The entry's `records` choose what a
  deployment contributes.
- **Ids from the deployment, merges from a reviewed table.** An entity is
  `<kind>:<deployment>/<name>`, and `aliases` says what two deployments catalogued under
  different ids. Merging components by repository slug (§4.1) was dropped: a reference to a
  component (`dependsOn`, `subcomponentOf`) names the component, not its repository, so the two
  ids would disagree. With one scheme every reference resolves.
- **People by email.** Group membership and ownership point at user refs, so the connector
  attaches each referenced user's email as `login`, listing users on a resync and looking them up
  on a refresh. One person in two deployments is one `User`.
- **An empty catalog is a failure.** Backstage answers a token denied `catalog.entity.read`
  with an empty list, not a 403, so a resync that lists no entities and no users fails unless the
  entry sets `allowEmpty`. Otherwise one misconfigured token would remove a deployment.
- **A failed deployment fails `seikika report`.** The report is a gate, so it names the
  deployment and stops; `--skip <entry>` reports the rest. A served portal keeps the last
  snapshot of a failed entry instead, which the acceptance does not yet exercise.

Gaps found while building it:

| Gap | Effect | Proposal |
|---|---|---|
| `seikika test` cannot assert that an entity does not exist (`entity()` errors) | The package test cannot pin that an aliased duplicate merged away; the acceptance checks the entity set instead | An `exists(id)` function for test assertions |
| CEL in map rules has no local bindings or functions | The package repeats one reference idiom in every rule | A `let`-style binding, or connector-provided ids |
| yamark 0.6.1 needs two passes on the package fragment | `format --check` fails after one `format` | Report upstream with the input |

### 4.6 The same records from files

The git-files connector's `backstage` setting reads `catalog-info.yaml` files and sends the records
of the Backstage connector, so a team can turn Backstage off without a change of id
(D01MAP68YNBTJ933PX2Z8JJNF41). Both connectors build a record with the same library,
`seikika_connector_backstage::model`. The files hold no relations, so git-files derives them as
Backstage's `BuiltinKindsEntityProcessor` does, in both directions and across every file read.

| Choice | Why |
|---|---|
| Groups and users only from `orgFrom` | Membership decides access, and any repository can hold a file |
| A conflict between repositories keeps the one already read, or uses neither | An owner or a tag can decide access too |
| A broken file keeps what it declared and fails the read, and other files go on (D01MATFDTW95SBHM7JP4XRVDN74) | A typo must not look like a removal, or stop anybody else |
| The portal keeps the last look as the connector's cursor (D01MAV06R7TGJ01ZZ9BJKTCR2Y2) | A restart must not change whose a broken file's entities are, or hold up removals |
| A name without a file fails the read and removes nothing, the last declaration in a file counts, and each entity names its file (D01MAV1A5M723MZV7TT1DCC5ERW) | Ten agents that left Backstage needed it |
| No refresh by id | An entity's relations come from every file |
| One look at the files answers each kind once, for up to 60 seconds | The portal asks for each kind in its own command. Reading every repository seven times would spend GitHub's API limit |

It does not run custom processors or fetch URLs. A catalog that depends on either keeps a
catalog-only Backstage. [Comparison with a running Backstage](../research-log/2026-12-25-reading-backstage-catalog-files-directly.md)

## 5. One warehouse for every layer

### 5.1 The duplication

A parent nests each child's publication verbatim in `children[].report`, so every byte a leaf
publishes is stored again at every ancestor. `warehouse/measure.py` builds real portal trees
(fan-out 3, 50 services per leaf, the federated-storage catalog), runs `seikika report` on each,
and measures:

| Depth | Portals | Leaves' bytes | Nested copies | Warehouse | A leaf changes: nested | A leaf changes: warehouse |
|---|---|---|---|---|---|---|
| 1 | 4 | 192 KB | 422 KB (2.21×) | 129 KB (0.67×) | 295 KB | 27.2 KB |
| 2 | 13 | 582 KB | 2.0 MB (3.47×) | 326 KB (0.56×) | 1.0 MB | 32.0 KB |
| 3 | 40 | 1.77 MB | 8.4 MB (4.76×) | 932 KB (0.53×) | 3.3 MB | 35.9 KB |

Nested copies grow with depth, as the request suspected. The warehouse stays below the leaves'
own bytes, because publications repeat themselves: a 3-service leaf publication is 41 KB, of
which 35 KB is `kinds`, the same schema in every portal.

### 5.2 The design

`warehouse/cas.py` is a content-addressed (Merkle) store in SQLite that every layer writes to:

- **Chunks.** Each JSON object of 256 bytes or more is stored once, by the SHA-256 of its
  canonical form, and replaced in its parent by `{"$cas": hash}`. `$cas` is reserved; a JSON
  Schema's own `$ref` is stored as written.
- **Refs.** A portal publishes by moving its own ref (`portal/publication`) to a root hash, with
  an epoch and version. One writer per ref. A lower version in the same epoch, or the same
  version with other content, is refused, as federated storage refuses a rewind today; a new
  epoch is a reset, counted and shown as it is there.
- **Parents reference, not copy.** A parent's publication points at its children's roots.
- **Reads follow grants.** A principal reads a hash only if it is reachable from a root it was
  granted. A portal cannot publish a ref it cannot read itself, so a division cannot launder a
  child's admin-only view into its own public publication. Effective visibility is the
  intersection along the path, as in [federated-storage.md](./federated-storage.md) §6. Only
  the portal whose current root it is can grant it.
- **No dedup oracle.** A publish returns only the root, not how many blobs were new: that count
  would tell a writer that someone else already stored the bytes it guessed.
- **Views per audience are cheap.** An admin view shares every chunk with the public view except
  what differs: 17.9 KB extra on a 65 KB view.

| Grant check | Result |
|---|---|
| A division cannot launder a child's admin view | refused |
| The company reads the division it was granted | allowed |
| The company cannot read a child's admin view through the division | refused |
| A rewind (lower version, same epoch) | refused |
| Other content at the same version | refused |
| A grant by a portal that does not own the root | refused |
| A JSON Schema `$ref` in a publication | round-trips |

### 5.3 Limits

- **No authentication.** The prototype trusts the caller of `publish` and `grant` to be the portal
  it names. A real store binds that to the writer's credential, as served portals bind a token to
  a principal today.
- **One trust domain.** A shared store assumes the layers trust one operator with the bytes. Between
  companies (the acquisitions of §4) keep one copy per boundary: the acquirer's warehouse holds
  what it read, and the acquired company's holds its own.
- **The root's response is not smaller.** A client that wants a whole tree still downloads it;
  the saving is in storage and in what moves on a change, unless clients fetch by hash.
- **The store is not the point.** Postgres (one table of blobs, one of refs) or a bucket with
  conditional writes holds the same layout. Today's publication transports can carry a root hash
  instead of a document.
- **Not built into Seikika.** The prototype is 150 lines of Python over the publications Seikika
  writes today; publications v2 would make the chunk boundaries part of the format.

## 6. Adapters both ways

### 6.1 Backstage providers as Seikika connectors

`adapters/backstage-provider-host/host.cjs` runs Backstage catalog modules, unmodified from npm,
as one Seikika connector. It builds a real Backstage backend (`createBackend`) with a stand-in
`catalog` plugin that offers the real `catalogProcessingExtensionPoint`, captures each provider
the modules register, and replaces the scheduler so a provider reads only when Seikika sends
`resync`:

| Backstage | Seikika protocol |
|---|---|
| `applyMutation({type: 'full'})` | records, then `snapshot_complete` for each kind, if every provider applied a full mutation without failing |
| `applyMutation({type: 'delta'})` | records and deletes; outside a command, an `open`ed command |
| A task that throws | `complete` with status `failed`, so nothing is deleted |
| The provider's schedule | Seikika's freshness policy (the captured task runs on `resync`) |

`@backstage/plugin-catalog-backend-module-puppetdb` 0.2.28, unmodified, read a stand-in PuppetDB,
passed `seikika connector test` (12 passed, 0 failed), and Seikika scored its three hosts on a
`config-management` scorecard (the host whose last Puppet run failed: no level).

Not hosted: processors and `EntityProviderConnection.refresh` (which asks the catalog, not the
provider, to re-process). Backstage providers have no fetch-by-id, so a scoped refresh of one
entity is a full read; Seikika's protocol asks for less of a source than its own connectors give.

### 6.2 Seikika connectors as Backstage providers

`adapters/backstage-module-seikika/index.cjs` is a Backstage backend module (`createBackendModule`
for the `catalog` plugin). For each `catalog.providers.seikika.<id>` it spawns a Seikika connector,
sends `resync`, and applies what comes back:

- **A full mutation only after a complete scan.** If the command succeeded and every kind got
  `snapshot_complete`, the provider applies `full`; otherwise a `delta` that adds and removes
  nothing. A failed scan cannot empty a Backstage catalog, which Backstage's own providers leave to
  each author.
- **Three mappings.** `catalog-info` (the record is an envelope), `seikika-publication` (an entity
  with its levels as `seikika.com/level-<scorecard>` annotations) and `resource`.

| Claim | Result |
|---|---|
| The Rust `seikika-connector-git-files` binary feeds a Backstage catalog | `Component:checkout`, `Component:search`, `API:cart` |
| A Backstage plugin's data, scored by Seikika, returns to Backstage with its level | `db-01` carries `seikika.com/level-config-management: none` |
| A failed scan removes nothing | 6 entities before the publication vanished, 6 after |

The second claim closes the loop: PuppetDB → Backstage provider → Seikika (scored) → publication
connector → Backstage, with no code changed on either side.

## 7. Backstage's Catalog API, answered by Seikika

`compat-api/server.mjs` serves Backstage's Catalog REST API from a served Seikika portal. It
forwards the caller's credentials, so each caller sees what Seikika lets them see, and builds a
view per caller and snapshot:

| Endpoint | Behavior |
|---|---|
| `GET /entities`, `GET /entities/by-query` | Backstage's filter grammar (OR across `filter` params, AND within one, existence, `relations.<type>`), cursors, ordering that excludes entities lacking the order field, `fullTextFilter` |
| `POST /entities/by-refs` | In order, `null` for a missing ref |
| `GET /entities/by-name/...`, `by-uid` | One entity |
| `GET /entity-facets` | Counts per value |
| `POST /refresh` | Seikika refresh of the entity's connectors |
| Every write (`locations`, `DELETE /entities`, `validate-entity`) | 501 |

Seikika entities become envelopes: ids become refs, fields become `spec`, relations get
Backstage's types and inverses (`ownedBy`/`ownerOf`, `partOf`/`hasPart`,
`consumesApi`/`apiConsumedBy`), Seikika's provenance becomes `seikika.com/source.<field>`
annotations, and any default the shim filled in is listed in `seikika.com/defaulted`. Kinds
Backstage does not define get `apiVersion: seikika.com/v1alpha1`.

`compat-api/check.cjs` reads it with Backstage's own `CatalogClient` 1.16.4 and validates with
`catalog-model` 1.10.3. The same validation runs on a real Backstage first, so a check a real
catalog fails proves nothing:

| Claim | Result |
|---|---|
| Control: a real Backstage's 10 entities pass the validation | pass |
| Every Seikika entity (43, Seikika's own kinds included) passes the entity policies and kind validators | pass |
| `getEntityByRef`, `getEntities` with a filter, a `relations.ownedBy` filter | pass |
| `queryEntities` pages 6 components over 3 pages, in order | pass |
| `getEntitiesByRefs` answers in order, with a gap | pass |
| Relations in Backstage's vocabulary, across companies (`apiConsumedBy`) | pass |
| A merged person is one User, a member of both companies' groups | pass |
| `getEntityFacets`, `refreshEntity` | pass |
| `addLocation` is refused (501), not faked | pass |

**Built** as `seikika-surface-backstage`, not as a route in core (D01M96X8TGAM7WXTFXRARRX1PCQ):
core keeps no Backstage vocabulary, and a Port surface can follow the same contract. The surface
reads `/v1/entities?include=relations` a page at a time instead of one request per entity, keeps
each caller's catalog while the snapshot is unchanged, serves Backstage's own kinds by default, and
gives ids that sanitize to the same ref a hash suffix each, so that the bare ref names nobody and
never passes from one entity to another that is added. On 2026-12-07 the 11 claims of
`check.cjs` (all but the control) held against it, served by `seikika serve` over the three
stand-in deployments; `scripts/backstage-acceptance.sh` runs them when `BACKSTAGE_NODE_PATH` names
a Backstage install. Design and protocol: [surfaces.md](./surfaces.md).

**Held against real catalogs.** [`experiments/backstage-answer-key`](../../experiments/backstage-answer-key/README.md)
loads public catalogs into a real Backstage and into Seikika, sends both the requests that Backstage's
clients and plugins send, and names the reason for every difference. It led to these rules
([D01MAT57XNBKS0HSB3F6JGJ3JEK](../decisions/D01MAT57XNBKS0HSB3F6JGJ3JEK.md), and
[D01MATDRQ9F34EN78RY82SF650Y](../decisions/D01MATDRQ9F34EN78RY82SF650Y.md) for missing APIs):

| Rule | Why |
|---|---|
| With `deployment`, an entity keeps the reference it has in that Backstage | A client's stored references and filters go on working after the move |
| Relations from an owner, system, domain, parent or dependency stay when the target is missing or hidden | Backstage does so, and the field already names the target |
| Relations to an API stay when Backstage itself does not have it; one that the portal hides stays out | The connector asks Backstage which targets are absent and names only those, in `backstage.missing` |
| Metadata and `spec` fields that no Seikika field holds are kept under `backstage` and served where Backstage has them | Plugins read annotations, labels and custom keys that no mapping can foresee |
| Annotations and labels of people stay out | They often hold directory ids |
| With `deployment`, `spec` spells references as the descriptor does and has only its keys | Three of three migration trials would not switch clients while a script that compares `spec.owner` with a short name silently found nothing |
| The package records the form of a reference (`name`, `kind:name`), not its text | The portal decides who may learn that an entity exists |
| Without `deployment`, answers give full references and filters accept short ones | Several Backstages spell the same team differently |

## 8. Threats to validity

- **Synthetic catalogs.** The three companies' catalogs are small and written for the demo; they
  exercise each identity case once. A real acquisition's catalog has more edge cases (renamed
  groups, users without email).
- **One provider.** The provider host is proven on PuppetDB, which needs only config and HTTP. A
  provider that needs Backstage's URL reader, token manager or database (GitHub org, LDAP with
  incremental ingestion) needs more services stood in.
- **Changelog counts.** `**BREAKING**` entries are what Backstage's maintainers label; an
  unlabelled break is missed, and one entry can be large or trivial.
- **The warehouse is a prototype**, measured on storage and change bytes, not on read latency or
  concurrent writers.
- **Names can collide.** The proof-of-concept shim and the Backstage module turn Seikika ids into
  Backstage names by replacing characters Backstage forbids, so two ids that differ only in those
  characters become one ref. The built surface gives each of them a hash suffix (§7); the Backstage
  module still collides.
- **An independent review of the code** (Open Code Review, delegate mode) found that the provider
  host reported an empty, complete snapshot when no provider registered, that the outage claim
  could pass without the portal trying the stopped deployment, and that the warehouse leaked a
  dedup oracle and let any caller grant. All are fixed, and the proofs were re-run.

## 9. Decisions to take

1. Whether `reportSources` is retired into a publication connector, or kept as sugar that expands
   to one.
2. ~~Whether the Catalog API route is in core or a package with its own binary.~~ Decided: a
   surface, outside core (D01M96X8TGAM7WXTFXRARRX1PCQ).
3. Whether publications v2 is content-addressed by default, or only when a shared store is
   configured.
4. Whether the provider host is distributed as an npm package that pins Backstage versions, and
   who keeps those pins current.

## Sources

- Backstage packages on npm, read with `npm pack` and `npm view <pkg> time` on 2026-12-06:
  `@backstage/catalog-model` 1.10.3, `@backstage/catalog-client` 1.16.4, `@backstage/config` 1.3.11,
  `@backstage/plugin-catalog-backend` 4.0.6, `@backstage/backend-defaults` 0.19.1,
  `@backstage/backend-plugin-api` 1.12.0, `@backstage/plugin-catalog-node` 3.0.0,
  `@backstage/frontend-plugin-api` 1.0.0, `@backstage/plugin-catalog-react` 4.0.0,
  `@backstage/plugin-scaffolder-node` 1.0.1, `@backstage/plugin-techdocs-node` 2.3.0,
  `@backstage/core-plugin-api` 1.13.0, `@backstage/plugin-permission-common` 0.9.13,
  `@backstage/plugin-search-backend-node` 1.4.10, `@backstage/backend-common` 0.24.1,
  `@backstage/plugin-catalog-backend-module-puppetdb` 0.2.28. Their CHANGELOG.md files are the
  primary source for §2; the per-package table is `experiments/backstage-compat/results/surface-churn.json`.
- Backstage's EntityProvider interface and `catalogProcessingExtensionPoint`: the type declarations
  in `@backstage/plugin-catalog-node` 3.0.0 (`dist/index.d.ts`), run in §6.
- Backstage's Catalog REST API: `@backstage/catalog-client` 1.16.4, generated from the catalog's
  OpenAPI spec, run against both a real catalog and the shim in §7.
- Seikika's own designs: [federation.md](./federation.md), [federated-storage.md](./federated-storage.md),
  [federation-inventory.md](./federation-inventory.md), [connector-control.md](./connector-control.md),
  [connector-adapters.md](./connector-adapters.md), [backstage-comparison.md](./backstage-comparison.md).
- Hands-on record: [research log, 2026-12-06](../research-log/2026-12-06-radical-compatibility-with-backstage-federation-as-connectors-a.md).
