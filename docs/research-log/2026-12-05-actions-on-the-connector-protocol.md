---
date: 2026-12-05
pr: 384
commit: 0907582c5f
---

# Actions on the connector protocol

D01M93WWPNRQ4ZACJ7HX61CPY54. Executor protocol v1 is deleted; preview and run are connector commands.
The research behind it read Port Ocean (`a7cf416`), port-agent (`858f275`), the Airbyte protocol
(`79375c2`), crossplane-runtime (`1a3c847`), Terraform (`443ebd7`), the MCP specification
(`e1effa0`), the Language Server Protocol (`78d0093`), Backstage (`62ea43e`), Temporal's TypeScript
SDK (`57c7bb9`), the Kubernetes dry-run KEP and GitHub's REST description, cloned locally; the
decision's evidence table cites the files.

| Check | Result |
|---|---|
| `cargo test --workspace --no-fail-fast` | 85 of 86 test binaries pass. `seikika-api`'s `confine::tests::a_confined_connector_cannot_read_a_sibling` fails in this container (Landlock is available but does not stop the read here); `confine.rs` is unchanged. `a_released_lease_is_free_while_children_are_spawned` failed once under load and passes alone |
| `cargo clippy --workspace --all-targets -- -D warnings` | Clean |
| `cargo test -p seikika-connect-core --test probes` | 31 pass, 3 of them new: the `actions` probe previews with a plan, runs once, tracks a record and cancels it |
| `node extensions/connectors/sandbox/check-native.mjs target/debug/seikika` and `node npm/site/scripts/connector-sandbox-data.mjs` (offline) | Both report the failures `cards.json` lists for all ten cards; the new `acting` card passes 19/19, including the two action checks |
| `python tools/validate.py` (reference portal) | 43 messages, 0 errors, including a run without `run_id` rejected |
| `python tools/reference.py --check` | 0 assertions failed |
| `python scripts/validate-parity.py` | 50 checks, 0 mismatches, including a removed `in-image` executor whose error names the replacement |
| `npm run check` in `experiments/typescript-builder` | The builder output equals the reference manifest (591 lines) |
| `seikika skills check .seikika/writing-skill.json` on `reference/connector-protocol.md`, `reference/contracts.md`, `maintainers/index.md` | Gold. The new example lines on the protocol page validate against `connector-messages.schema.json` (Draft 2020-12, 8 of 8) |

Not verified: a real GitHub connector carrying out `install-approved-app` (the github connector's
actions are specified in `examples/reference-portal/actions/README.md`, not built); the Node,
Python and Go SDKs, which stay read-only.
