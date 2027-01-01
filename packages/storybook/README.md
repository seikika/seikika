# storybook

[Check component coverage in Storybook](https://seikika.com/packages/storybook/).

Check Storybook setup in React and React Native Web projects. The package scores configuration, dependencies, accessibility tooling, telemetry settings, and CI.

## Add the package

Use Node.js 22 or later and install `seikika-facts` and `seikika-connector-runner` alongside the CLI.
For a source build, run `cargo build --locked -p seikika-facts -p seikika-connector-runner` and add `target/debug` to `PATH`.
The package declares its own source. Set `configs` to an array of checkout-relative Storybook configuration globs.
Run `node packages/storybook/measure.mjs` at the checkout root to see the default measurements without a portal.

```yaml
include:
  - package: ./vendor/storybook
    with: {configs: ["**/.storybook/main.*"], requireA11yAddon: true}
```

Vendor this directory under the portal and run `seikika validate .seikika` and
`seikika report .seikika --all` from the checkout. Remove the old workspace
inventory for these kinds when upgrading. The new source is `storybook`.
See [migration and provenance](../../docs/reference/workspace-connector.md#upgrading).

## Scorecard: `storybook-catalog` (kind `Storybook`)

| Level  | Rules                                                     |
| ------ | --------------------------------------------------------- |
| bronze | `has-config`, `has-storybook-dep`, `has-stories`          |
| silver | `a11y-addon`, `telemetry-disabled`, `ci-builds-storybook` |
| gold   | `ci-tests-stories`, `a11y-fails-on-violation`             |

Live Storybook / Playwright execution is left to app CI; this scorecard
only reads static config and workflow text.

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `requireA11yAddon` and whether the catalog needs accessibility checks.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/storybook/tests` and inspect the 2 fixture checks.
This check covers Storybook configuration. Verify other provider versions separately.
Installing the addon cannot establish accessible interactions. Test rendered stories with a keyboard.
