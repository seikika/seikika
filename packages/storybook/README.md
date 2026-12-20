# storybook

[Check component coverage in Storybook](https://seikika.com/packages/storybook/).

Check Storybook setup in React and React Native Web projects. The package scores configuration, dependencies, accessibility tooling, telemetry settings, and CI.

## Add the package

Install `seikika-storybook` and `seikika-connector-runner` beside the CLI.
From the source checkout run `cargo build --locked -p seikika-storybook -p seikika-connector-runner`.
The package declares its own source. Set `configs` to an array of checkout-relative Storybook configuration globs.
Run `seikika-storybook` at the checkout root to see the default measurements without a portal.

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
