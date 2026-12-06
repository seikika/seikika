---
date: 2026-12-06
---

# Faster pre-push checks and hermetic tests

A retrospective of one long maintainer session (1,696 tool calls) timed each local step on a 4 vCPU cloud container with warm caches. Three causes are fixed here.

| What | Before | After |
|---|---|---|
| `seikika report .seikika -o standard` | 23 s, exit 1 under `--fixtures` (Python coverage incomplete) | 0.6 s, exit 0, byte-identical `.seikika/STANDARD.md` |
| `scripts/check-generated.sh`, clean tree | about 50 s: two report runs | 26 s: one report run |
| A ratchet regression in that script | "1 regression(s)", then a second 24 s report to find the rule | Prints each worse rule with its evidence, e.g. `short-functions: + execute at src/report.rs:2069: 85 lines` |

Tested the three ratchet paths: a clean tree (`ok`), a baseline with one campaign removed (`STALE`, then `wrote` under `--write`), and a real regression (`FAIL` with the rule and its evidence). `--write` still runs `--ci` first: `--update` alone refuses a regression under a local hold that `--ci` accepts.

Two tests failed in this container without a code fault:

- `confine::tests::a_confined_connector_cannot_read_a_sibling` fails as root. Run as uid 65534 with `setpriv`, the same binary passes: root's capabilities open a sibling's `/proc/<pid>/environ` whatever Landlock scopes. It now skips as root unless `SEIKIKA_REQUIRE_LANDLOCK` is set; CI sets it and runs as the runner user.
- Two `crates/seikika-api/tests/mcp.rs` tests failed whenever `SEIKIKA_CONNECTORS_DIR` or `PATH` held the built connectors, because `builtin:github` then resolved to the real binary, which lists no actions. The tests now point each built-in connector at a program that does not exist; all 10 pass with and without the variable.

Not measured here: the docs build and the test runner, which have their own changes.
