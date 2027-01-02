# pnpm-expo

[Check an Expo app in a pnpm workspace](https://seikika.com/packages/pnpm-expo/).

Check pnpm workspace and Expo app setup in a monorepo. The package compares toolchain settings and checks the workspace and Expo project configuration.

## Add the package

Use Node.js 22 or later and install `seikika-facts` and `seikika-connector-runner` alongside the CLI.
For a source build, run `cargo build --locked -p seikika-facts -p seikika-connector-runner` and add `target/debug` to `PATH`.
The package declares its own source. Set `apps` to one checkout-relative app glob.
Run `node packages/pnpm-expo/measure.mjs` at the checkout root to see the default measurements without a portal.

```yaml
include:
  - package: ./vendor/pnpm-expo
    with: {apps: apps/*/app.json, requireHoisted: true}
```

Vendor this directory under the portal and run `seikika validate .seikika` and
`seikika report .seikika --all` from the checkout. Remove the old workspace
inventory for these kinds when upgrading. The new source is `pnpm-expo`.
See [migration and provenance](../../docs/reference/workspace-connector.md#upgrading).

## Operator notes (toolchain gold)

Gold `toolchain-aligned` reads every workflow `node-version:` token. **Every `node-version:` must
be a concrete number**, including matrix jobs — do not use `node-version: ${{ matrix.node }}`.
The connector captures the first non-space token; `${{` is not a semver major and fails
`ciNodeSatisfiesEngines`. Prefer literal majors in each job (or `node-version-file`) so mise /
`packageManager` / CI stay aligned.

## Scorecards

### `pnpm-workspace` (kind `JsWorkspace`)

| Level | Rules |
|---|---|
| bronze | `has-workspace-file`, `package-manager-pinned`, `root-lockfile` |
| silver | `ci-frozen-install`, `linker-policy-declared` |
| gold | `toolchain-aligned`, `no-unbounded-root-deps` |

### `expo-app` (kind `ExpoApp`)

| Level | Rules |
|---|---|
| bronze | `has-expo-dep`, `has-app-config`, `single-canonical-eas` |
| silver | `sdk-packages-present`, `metro-uses-expo-default`, `doctor-pinned-in-ci` |
| gold | `eas-profiles` |

`expo-doctor` as a live runner job is deferred; CI pin detection is static from workflows.

Run `node packages/pnpm-expo/tests/app-scope.mjs` after building the binaries and CLI.
It copies the package to a temporary checkout, compares the command's records with the
portal's records and checks app membership. The deprecated `expoAppGlobs` stays inert.

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `requireHoisted` and workspace and app requirements.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/pnpm-expo/tests` and inspect the 4 fixture checks.
This check covers pnpm workspace and Expo app manifests. Verify other provider versions separately.
A consistent workspace file cannot demonstrate that a mobile build works. Exercise the target runtime separately.
