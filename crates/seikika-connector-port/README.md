# seikika-connector-port

[Read a Port blueprint and its entities](https://seikika.com/connectors/port/).

A Seikika connector for Port catalogs and self-service actions. Use one connector entry per Port installation. Each entry has its own credentials, snapshots, source identity, and action bindings. See the [two-installation example](../../examples/port-federation/README.md) and the [design and API sources](../../docs/design/port-compatibility.md).

| Configuration | Purpose |
| --- | --- |
| `installation` | Stable lowercase label. Keep it distinct across installation entries. |
| `url` | Regional API origin. Defaults to `https://api.port.io`. Use `https://api.us.port.io` for US accounts. A `/v1` suffix is optional. |
| `clientId`, `clientSecret` | Port machine credentials. Reference your Seikika secret provider. |
| `blueprints` | Exact Port blueprint identifiers to read. Omit to discover all visible blueprints. A missing configured blueprint fails the snapshot. |
| `allowEmpty` | Allows an empty blueprint inventory. Defaults to false. |
| `includeWorkflows` | Includes modern workflow summaries in `port-action` alongside legacy action definitions. Defaults to false. |
| `actions` | Map from Seikika action names to Port bindings. A workflow binding has `identifier`, `remote: workflow`, and optional `triggerNode`. Workflow submission requires `unversionedTrigger.expectedVersion`. |
| `journalDir` | Existing absolute directory on persistent storage when actions are bound. All workers for this portal and installation must share it. |
| `uiUrl` | Optional Port web app origin for the legacy self-service page. |

A resync reads blueprints, entities, legacy action summaries, and native scorecard definitions. `port-entity` supports refresh by external ID. `port-run` tracks a dispatched action or workflow through refresh. An action definition summary includes input names and backend type. Run records contain the upstream ID and status. The connector keeps API credentials, backend configuration, Port invocation payloads, and run responses out of connector messages.

Action bindings use `executor: {type: connector, connector: NAME, identity: service}`. Define the inputs and permission for each Seikika action. For a Port day-two or delete action bound to a blueprint, provide an entity with `portInstallation`, `portBlueprint`, and `portIdentifier`. The action preview checks the live definition and target and returns the effect for confirmation. Port evaluates its own input and approval policies on execution with the configured machine account. Port exposes the upstream run status for verification. Operators handle cancellation in Port.

The connector durably reserves a Seikika run ID before mutation. A completed receipt makes redelivery read the original upstream run. An ambiguous submission leaves a reservation and requires checking Port before starting a new run. Use a dedicated protected journal directory for each Seikika portal. The filesystem must provide atomic exclusive creation and rename across workers. Keep receipts for the complete redelivery window. The connector syncs receipts and their directory on Unix.

Port's trigger cannot bind a workflow run to a version. Seikika leaves workflow submission disabled by default. Use `unversionedTrigger.expectedVersion` only for low-risk workflows where you control edits in Port. Seikika checks that version before preview and submission. If Port starts a different version, the connector keeps the receipt and returns the Port run ID with the error. Workflow discovery and reading existing runs are separate from the trigger setting.

Standalone commands use the same `SEIKIKA_CONNECTOR_CONFIG` variable as the supervised connector.

```sh
seikika-connector-port capture > port.ndjson
seikika-connector-port capture-run RUN_ID
seikika-connector-port publish-scores report.json
```

`capture` performs read-only catalog calls and emits records suitable for fixture replay. `capture-run` reads one existing run and accepts `--workflow` for a modern workflow run. `publish-scores` previews the Port entities it would write. Add `--apply` to upsert assessment results from a complete live report into the configured installation's `seikikaAssessment` blueprint. The example includes the destination schema and an independent Oracle.
