# Port catalog implementation

[Map a Port blueprint into the catalog](https://seikika.com/packages/port/).

Use the same standards to assess several Port installations. The package maps each installation’s records into the Seikika catalog. Include the package once and declare one `builtin:port` connector per installation with `port-blueprint`, `port-entity`, `port-action`, and `port-scorecard` records. Choose the team responsible for handling findings with the `owner` parameter. [Connector README](../../crates/seikika-connector-port/README.md)

```yaml
include:
  - package: packages/port
    with:
      owner: group:platform
```

The scorecards check team assignment, blueprint descriptions and required properties, action descriptions and backend configuration, and the presence and descriptions of a native Port scorecard's rules. The fixture tests include both conforming and deficient records. Use the standards as a starting point and revise the obligations for your installation.

```sh
seikika test packages/port/tests
seikika report packages/port/tests --fixtures --all
```

The [federation example](../../examples/port-federation/README.md) includes the Port-compatible API, action routing, an Oracle for a disposable Port account, and the steps to publish independent assessments back into Port.

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `owner` and the catalog mapped from Port.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/port/tests` and inspect the 8 fixture checks.
This check covers Port catalog exports. Verify other provider versions separately.
An object outside the mapped blueprints may be absent. Check the export before treating the result as a complete inventory.
