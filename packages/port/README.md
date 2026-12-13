# Port catalog implementation

[Map a Port blueprint into the catalog](https://seikika.com/packages/port/).

This operator SDLC package maps Port records into Seikika's catalog and evaluates the implementation against independent standards. Include the package once and declare one `builtin:port` connector per installation with `port-blueprint`, `port-entity`, `port-action`, and `port-scorecard` records. Choose the team responsible for handling findings with the `owner` parameter. [Connector README](../../crates/seikika-connector-port/README.md)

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
