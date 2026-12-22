---
date: 2026-12-21
---

# Gradual discovery

Historical trial at [0bc8d288](https://github.com/seikika/seikika/tree/0bc8d288). The team retired this CLI prototype. All relative source links and commands below refer to that checkout.

The first release candidate exposes the inventory and an opt-in local measurement. The [30-project trial](../../experiments/gradual-discovery/RESULTS.md) missed the joint thresholds in every arm. We kept declarations advisory and enrolled two Node trees and two Rust workspaces for actual checks.

## Try it locally

Build the CLI in a prepared development checkout. Reading source requires no project execution. Use a practice or a relative file path to see supporting locations and review steps.

```sh
cargo build --locked -p seikika-cli --bin seikika
target/debug/seikika discover .
target/debug/seikika explain types --local .
target/debug/seikika explain scripts/check-browser-waits.mjs --local .
target/debug/seikika discover . --json
```

The bundled [library](https://github.com/seikika/seikika/blob/0bc8d288/crates/seikika-cli/src/discover/library.json) describes task locations, source extensions, tool commands and common review paths. A task match is a candidate. A file explanation lists repository-level candidates for the relevant language. It cannot prove the task runs on that file. Missing tasks stay unknown.

The [enrollment](https://github.com/seikika/seikika/blob/0bc8d288/.seikika/gradual.json) uses relative paths. An optional `tasks` array adds task files such as a custom build recipe. The most specific `scopes` prefix wins (`maintained`, `fixture` or `review`). The `node` array selects trees for measurement, with fixture and review overrides excluded. The `rust` array selects whole Cargo workspaces. Rust scope hints do not exclude workspace members. Use `--mode root` or `--mode library` to inspect without annotations.

## Run the gate

Use a trusted checkout only. Measurement can run build scripts, procedural macros and local tools. The run used Node 24.22.3 and Rust 1.97.0 with Clippy and both workspaces' locked dependencies cached for offline use. Install the normal repository dependencies first. This pilot keeps the following analysis tools separate from the workspace packages.

```sh
export SEIKIKA_NODE_TOOLS="$(mktemp -d)"
npm install --prefix "$SEIKIKA_NODE_TOOLS" --ignore-scripts --no-audit --no-fund \
  typescript@5.9.3 @types/node@26.6.11 eslint@10.17.0 @eslint/js@10.0.1 \
  typescript-eslint@8.75.0 globals@17.15.0
export RUSTUP_TOOLCHAIN=1.97.0
mise run check:gradual
```

Direct dependencies are pinned here. Transitive resolution and local import availability may vary. A tool or scope change requires review. The task compares against the [reviewed baseline](https://github.com/seikika/seikika/blob/0bc8d288/.seikika/gradual-baseline.json) and never updates it. For a first observation, save `target/debug/seikika discover --measure --json` separately and inspect the profile, scope, unresolved imports, waivers and diagnostic lists. Use only a successful observation as a baseline. Exit 0 means observed without a baseline or passed against one. Regression exits 1. Unavailable evidence exits 2.

The Node profile runs checkJs with and without strict mode and an embedded ESLint recommended profile with Node globals and TypeScript parsing. It measures these fixed checks independently of project lint config. Clippy runs locked, offline, on all workspace targets. Every member needs a compiler artifact. Existing stricter project checks still apply. File and package identities, diagnostic counts by fingerprint, and waiver counts matter. A deletion needs review. A matching JS to TS extension change can carry the identity forward.

For a milestone append `--advance converted`, `--advance linted` or `--advance checked` to the direct comparison command below. The committed baseline already includes this conversion, so requesting it again should fail until the next one. Review the next baseline after improvement to retain the gain.

```sh
target/debug/seikika discover --measure --baseline .seikika/gradual-baseline.json
```

## Adoption results

Measured the parent sources and the edited sources with the same enrollment using the frozen implementation. The [conversion milestone](../../experiments/gradual-discovery/adoption.json) passed with one gain in each category. The revised profile (schema 2) independently reproduced the ending totals and passed against the new baseline.

| Enrolled population | Before | After |
|---|---:|---:|
| Basic type check clean | 43/55 | 44/55 |
| Strict type check clean | 34/55 | 35/55 |
| Lint clean | 51/55 | 52/55 |
| TypeScript source files | 34/55 | 35/55 |
| Clippy clean | 42/42 | 42/42 |

- Added JSDoc to the browser-wait check, taking its strict diagnostics from five to zero. Converted its test to `.mts` and typed the assertion.
- Linked the connector's JavaScript retry options to its existing declaration. Basic errors fell from one to zero, strict errors from 26 to 23.
- Removed the unused parameter in the GitHub retrospective helper. Three files with unresolved modules remain in the denominator, in the GitHub emulator and UI scripts.

This is partial adoption. No coverage claim extends beyond the enrolled roots, enabled Cargo features or measured environment. A clean file can still use weak types. Waiver detection is a conservative source scan and fingerprints can collide on repeated messages. The ten [post-run challenges](../../experiments/gradual-discovery/counterexamples.py) demonstrate particular fixes, without establishing that the gate catches every suppression.
