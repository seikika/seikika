# Catalog software assets and reuse a standard across kinds

A payments operator needs a service, a published library and a release workflow on one inventory
page. Each has its own identity and detail page. One standard checks whether the service and
library declared a source path. The workflow is present even though it has no scorecard.
The [team's source policy](catalog-policy.md) defines both the standard and the deployment
registry's pairing requirement. The five [fixture records](fixtures/inventory.ndjson) include
two related assets, a datastore and a registration.

## Open the catalog

Use a CLI and report UI built together from a checkout that supports manifest `collections` and
`traits`. From the repository root, run:

```sh
export PATH="$PWD/target/debug:$PATH"
cd examples/mixed-software-inventory
seikika validate .
seikika test .
seikika report . --fixtures -o web --out /tmp/payments-inventory
```

The assertions cover source selection, both dependency target kinds, the service claiming the
registration and a derivation with no diagnostics.
Open `/tmp/payments-inventory/index.html#catalog?collection=software` in your browser
or select **Software inventory** from the report catalog. The example replays a local snapshot.
It needs no account, database or network service.

| Reader action | Expected result |
| --- | --- |
| Open the software inventory as a grid | Payments API, Payments client and Release workflow appear with shared Name, Kind and Owner columns. |
| Switch to cards | The service shows its replicas, the library shows registry and version, and the workflow shows its trigger. |
| Open the library, then switch to Published packages | The detail page belongs to `library:payments-client`. The same ID appears in both collections. |
| Open Source declarations | The service and library appear together because both implement SourceLocated. The library has no observed path. |
| Open the Source location scorecard | Payments API has a passing rule. Payments client has an unknown rule because its source omitted the path. Release workflow has no result on this scorecard. |

If validation reports an unexpected top-level property, check the CLI build that runs the command.
A reader opening an older exported report sees the UI bundled when that report was created.
Generate a new export after upgrading.

## Choose the model from the repository evidence

Start with the assets the team actually maintains. Give each independently identified asset a
kind. Keep the ID stable when the display name or file path changes. A connector or
`kindExtensions` entry can contribute more observations to an existing identity.

Record the existing requirement's owner, scope, rationale, evidence source and current
enforcement. Here the Payments team owns source declarations for services and libraries; its
release workflow has a different lifecycle and no such requirement. An operator adopting this
example should substitute their team's policy before introducing a gate.

| Reader's question | Manifest feature | Decision in this portal |
| --- | --- | --- |
| Which assets should the team see together? | A named collection | `software` includes three kinds. `published` selects Library with `published == true`. |
| Which kinds support the same observation? | A trait | Service and Library declare a string `path` and explicitly implement SourceLocated. |
| Which observations count toward this standard? | A scorecard subject | `trait: SourceLocated` evaluates one rule for both concrete kinds. |
| Which things can a dependency point to? | A bounded relation | Service.dependsOn accepts Library and Datastore. |
| Can two records claim the same registration? | Bounds at each end of a relation | A service can claim at most one registration. Each registration expects exactly one claimant. |

### Publish overlapping collections

`collections[].kinds` selects the concrete kinds. Name and Kind are available on mixed grids;
`columns` adds shared scalar fields in the chosen order. Every selected kind must declare each
shared column with a compatible type. In the [manifest](seikika.yaml), all three kinds declare
`owner`, and only Library declares `registry`. That makes Registry a useful column in Published
packages. Adding it to Software inventory would fail validation for the other kinds.

A collection can select `trait: SourceLocated` in place of `kinds`. In that form, shared columns
and filters must belong to the trait. The Source declarations view uses `columns: [path]`; a
new implementing kind can appear without editing that collection. A collection can narrow
membership with one equality predicate:

```yaml
- name: published
  title: Published packages
  kinds: [Library]
  where: {field: published, equals: true}
  columns: [registry, version]
```

The predicate also requires a shared scalar field. Missing or restricted predicate values do
not match. The default card follows each concrete kind's `display.facts`; readers still open
that entity's existing detail page. If an imported Component kind already has a string or enum
discriminator, a collection can choose the card's facts by value:

```yaml
cards:
  Component:
    discriminator: type
    variants: {service: [replicas], library: [license]}
```

Declare the discriminator and each variant field on Component. An absent or unrecognized
discriminator falls back to the kind's normal facts. The override changes the card in this
collection. Use the kind's page configuration for conditional detail sections.

The full [fixture manifest](seikika.yaml) and [kind display guide](../../docs/design/kind-display.md)
show how the collection and kind display work together.

### Read a served collection

Use a signed-in portal connection for the collection API. To serve the sample from the example
directory, start the CLI in one terminal:

```sh
seikika serve . --fixtures --listen 127.0.0.1:3097
```

In a second terminal with the same source-built CLI on your path, use its development identity
on this loopback listener. The example publishes its synthetic scorecard summaries and details
to its readers. On a shared portal use the authentication mode set by its operator.

```sh
PORTAL_URL=http://127.0.0.1:3097
seikika collection --url "$PORTAL_URL" --as user:reader -o json
seikika collection software --url "$PORTAL_URL" --as user:reader -o json
seikika scorecard source-location --entity workflow:release --url "$PORTAL_URL" --as user:reader
seikika get service:payments-api --url "$PORTAL_URL" --as user:reader -o json
```

The first read lists the portal's collection definitions. The second resolves its software
inventory for that viewer. For a long list, send `next` as `--after` and `snapshot` as
`--snapshot` on the next request. Member pages default to 100 IDs and accept up to 1,000.
Restart from the first page if the snapshot changed. The
third read explains why the workflow is outside the scorecard's scope. The last read returns
`fields.path` as `services/payments` and `provenance.path` as `connector:inventory`.
Applications can use `GET /v1/scorecards/source-location?entity=workflow:release`
for that eligibility explanation. For collections, use `GET /v1/collections` and
`GET /v1/collections/software`; agents can use the `catalog_collection` MCP tool with the
optional `name` argument. These dedicated reads cover collections declared by the local portal.
The static report is a snapshot of the data exported to its readers. Stop the example server
with Ctrl+C in the first terminal.

### Target a shared standard

The SourceLocated trait declares `path: {type: string}`. Each implementing kind supplies that
field under the same name in its own schema. The trait expresses a type contract. The collector
can still omit an observation for one entity. The scorecard names the trait in place of `kind`.
An existing `appliesTo` expression can narrow the eligible entities further. Expressions on a
shared scorecard can read the common fields declared in the trait. For example, `replicas` is
a Service field and does not belong in this shared rule.

Set the scorecard's summary and detail facets to cover the most restricted inputs on every
implementing kind. A shared rule or eligibility expression that reads an operator-only field
needs `facets: {summary: operator, details: operator}`. A protected input read only for evidence
needs the corresponding details facet. Validation checks these settings when a kind joins
the trait.

In this example, `size(entity.path) > 0` passes for an observed nonempty path, fails for an
observed empty string and reports unknown when the observation is missing. The library stays in
scope in the last case. Read the rule outcome to decide whether to repair a declaration or
investigate missing evidence.

### Check typed relations and exclusive claims

A relation mapping produces a list of target IDs. Set `to: [Library, Datastore]` to allow either
kind. A present ID of another kind produces `relation.wrong-kind`. A missing endpoint produces
`relation.dropped` unless the declaration explicitly sets `unresolved: ignore`. Correct the ID
or target kind, then replay the fixtures. The library and datastore both compute their consumer
IDs from the same inbound relation.

Each end of `cardinality` has its own bound. Set `outgoing` on the source and `incoming` on the
target. The values are `0..1`, `1..1` and `1..*`; omit an endpoint to leave it unrestricted.
The existing `many` setting alone does not check exclusive pairing. Two observations asserting
the same pair count as one pair. Two distinct entities claiming the same exclusive target
produce `relation.cardinality-conflict`. Both claims remain visible for investigation.

To reproduce a conflict, make a disposable copy of the example. In its fixture, duplicate the
service record. Give the copy the external ID `service:payments-canary` and change its
`data.id` to `payments-canary`. Keep its registration. Run `seikika derive .` in the copy.
The diagnostic identifies the two service claimants of `registration:prod-17` and their source
records. Remove the extra claim and replay the fixture to clear the conflict.

Run `seikika test . --format json` and inspect `diagnostics` along with the fixture results.
A required endpoint with no observed edge reports `relation.cardinality-unobserved`. Look at
the inputs and rerun after an incomplete collector catches up. Cardinality checks run on the
declaring portal's resolved identities. To check exclusivity across child portals, ingest and
reconcile their claims into one relation in the parent. Simply displaying two child reports
together leaves their registries independent. A served portal exposes operator diagnostics in
the administrator's Operations view. A Port-compatible scalar relation cannot represent two
targets and returns `null` in that case. Choose any CI enforcement explicitly.

## Migrate an existing portal

1. Add a named collection over the current kinds. Keep existing IDs, relations, scorecard
   names and routes. Export the report and compare the visible rows as the same reader.
2. Add a trait to two kinds only after their authors agree on the field's type and meaning.
   Compare per-entity results and scope before changing the target of an existing standard.
   Keep its scorecard and rule names when its obligation remains the same. Review any change
   to campaign counts, exceptions and the ratchet baseline.
3. Preserve string-valued dependency fields used by existing integrations. Add the typed relation
   alongside them; compare IDs, backlinks and unresolved references before retiring old fields.
4. Add bilateral bounds only when the authoritative system guarantees that cardinality. Review
   duplicates and missing observations across a full collection cycle before enforcing a check.
5. If an imported Component must split into new identities, map each original ID to its successor
   and review links, federated aliases, baselines, waivers and assessments separately. A view
   change alone needs no identity migration.
