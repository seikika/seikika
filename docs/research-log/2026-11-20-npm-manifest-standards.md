---
date: 2026-11-20
commit: 9b21d7e9bf
---

# npm manifest standards

**Context:** D76

`workspace` emits one `package-json` record per `package.json` outside `node_modules` (name, private or version, ranges, sibling lockfile, check scripts, whether CI runs `npm install`, secret shapes). `maintainer-package`: `ui/package.json` and `experiments/typescript-builder/package.json` both silver (private, `package-lock.json`, a `build` or `check` script; no description, no `engines.node`, and both CI jobs run `npm install`). Fixtures: focused gold, partial bronze, unsafe none. New rules and the scorecard are meta gold. `seikika test portal` 55/55. Workspace conformance 19/19 (package-json resync: 2 records). Ratchet `--update` then `--ci` matches; no regressions. Not run: `npm audit`, `npm ci` itself
