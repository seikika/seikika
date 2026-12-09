# Two Port installations in one Seikika portal

This portal reads Acme and Globex through separate Port connector entries. It retains both copies of `service/billing` and can run either installation's `deploy` action. The Backstage surface exposes a Component projection. The Port surface exposes both imported catalogs and the Component projection. The source installation remains responsible for its own data and action runtime. [Design](../../docs/design/port-compatibility.md)

## Replay the example

Build Seikika and its connectors from the checkout root. Run the fixture assertions and report.

```sh
seikika test examples/port-federation
seikika report examples/port-federation --fixtures --all
```

Acme's native `readiness` scorecard reaches bronze. Globex's reaches silver because its rule includes a description. These levels come from Seikika's review of the definitions. Acme's blueprint reaches silver and Globex's reaches bronze because it declares no required property.

```sh
SEIKIKA_CONNECTORS=off seikika serve examples/port-federation --fixtures
```

On a development listener at `127.0.0.1:8080`, sign in with `x-seikika-user: ada`. The Port catalog is at `/x/port/v1/blueprints`. The Backstage catalog is at `/x/backstage/api/catalog/entities`. Use the normal portal sign-in or the [Port machine exchange](../../crates/seikika-surface-port/README.md) for shared deployments.

## Use live Port installations

Confirm that your Port agreement covers the planned catalog reads, action runs, and score publication before connecting a live tenant. For testing Seikika's Port compatibility, follow the written-permission requirement in [Capture a live Oracle](#capture-a-live-oracle).

1. Set `ACME_PORT_URL` and `GLOBEX_PORT_URL` to their regional Port API origins. Supply `acme-port-id`, `acme-port-secret`, `globex-port-id`, and `globex-port-secret` through your Seikika secret provider. Grant the corresponding Port machine identities access to the catalog. Grant action execution separately for the entries that delegate actions.
2. Set `PORT_JOURNAL_DIR` to an existing persistent directory writable by the connector. Review the bindings, Seikika action permissions, and Port approval policies before enabling execution. For a low-risk modern workflow, set `remote: workflow` and `unversionedTrigger.expectedVersion` to its current Port workflow version. Supply the action's input schema in the manifest. Port starts the active version, so hold edits while the canary runs.
3. Start `seikika serve examples/port-federation`. Inspect a known entity from each installation. In the Seikika catalog, select the entity and preview the action for its installation. Confirm the effect. The run view shows the Port run ID and stays pending until Port reports a terminal outcome or the Seikika deadline ends.

Each installation can also be deployed in a separate child portal. Bind the action on that child and use [Seikika's federated action routing](../../docs/design/federated-actions.md) from the parent.

## Publish independent scores in Port

Create the destination blueprint once from [assessment-blueprint.json](assessment-blueprint.json) using an operator account. Give the publishing credential entity write access to this blueprint and read access to its schema. Run a complete live report from the checkout root.

```sh
seikika report examples/port-federation -o json --out port-report.json
seikika-connector-port publish-scores port-report.json
seikika-connector-port publish-scores port-report.json --apply
```

Set `SEIKIKA_CONNECTOR_CONFIG` for the publishing credential with `installation`, `url`, `clientId`, and `clientSecret`. Run publication separately for each installation. The first publisher command lists the selected rows without contacting Port. The second upserts one row per Seikika portal, scorecard, and assessed subject. Open the **Seikika Assessment** blueprint in Port and filter by installation or scorecard. Run one publication at a time per installation and portal. Retry with the same report if publication stops after a partial write.

## Capture a live Oracle

The offline fixtures are synthetic. For Seikika's live compatibility Oracle, obtain written permission from Port for the account, automated API reads, canary action and workflow runs, assessment writes, and any evidence we plan to publish. Keep using synthetic fixtures while that permission is pending. [Third-party permissions decision](../../docs/decisions/D01M9DTZ6P8F44KYTRDCZH15QMB.md) · [Port terms](https://www.port.io/legal/terms-of-service) · [Port MSA](https://www.port.io/legal/master-services-agreement)

Once that use is authorized, provision a disposable Port account with a canary blueprint, at least two entities, a relation, an action, and a native scorecard. Provide read credentials and the canary blueprint identifiers. Put the connector configuration in `SEIKIKA_CONNECTOR_CONFIG` through your secret manager or shell environment.

```sh
python3 examples/port-federation/oracle.py --blueprint service \
  --record /tmp/port-oracle.ndjson
```

The Oracle compares independent one-item pages to the connector catalog, including the raw team assignments, properties, relations, scorecards, and action summaries. Add `--include-workflows` to compare workflow discovery and versions. Include properties and ownership queries representative of your installation. Open the Seikika report to check the explicit team list and the unknown outcome for a query that Port still needs to evaluate.

For end-to-end evidence, preview and invoke a harmless canary on the served portal. Use a legacy action that requires approval. While waiting, compare the selected installation, machine identity, Port run ID, and approval status in both portals. Pass `--existing-run RUN_ID --expected-state pending` and add `--expected-status` with the exact Port API status. Repeat after a terminal outcome with its expected Seikika state. For a modern workflow, add `--workflow-run` and check the specific terminal state because Port reports `COMPLETED` for successful, failed, and cancelled runs.

After publishing from a complete live report, use `--published-report port-report.json` to verify the assessment rows independently through Port's read API. Repeat publication from the same report and repeat the check. The Oracle uses the configured read credential for this check. It never invokes an action or publishes data. Use `--binary PATH` for a source build. Keep captured NDJSON private. Confirm publication rights and review for confidential data before publishing any fixture based on a capture.

The [offline acceptance test](../../crates/seikika-connector-port/tests/contract.rs) runs these API comparisons and exercises confirmed actions and score publishing against two stand-ins.

```sh
mise run build
mise run acceptance:port
```
