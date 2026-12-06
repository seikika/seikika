---
date: 2026-12-04
pr: 341
commit: e5f4fcf8a8
---

# Building step 4: Group and User

| Check | Result |
|---|---|
| Reference portal, `tools/reference.py --check` and `crates/seikika-derive/tests/reference.rs` | Pass. `authz/tuples.expected.json` is unchanged: the core's membership and ownership derivations reproduce the three hand-written emits exactly. `expected/entities.json` changes only by `githubTeam` → `externalIds` and `displayName` → `name`, regenerated after review |
| `seikika test examples/reference-portal` with `SEIKIKA_OPENFGA_BIN` | 23 assertions pass; `authz/model.fga.yaml`: tests 3/3, checks 16/16, list_objects 3/3 with no hand-written membership emits |
| `cargo test -p seikika-authz --test fga` | 6 passed |
| `scripts/validate-parity.py` | 50 checks, 0 mismatches, with three new cases (`reserved.bound` twice, `reserved.redeclared`) |
| `seikika validate` on the migrated portals | 0 errors: reference-portal, acme-live, federated-actions/gitlab-org, nested-monorepo, the six federated-storage portals, experiments/backstage-compare |
| `experiments/typescript-builder`: `npm run check` | Builder output equals the reference manifest (601 canonical lines), with the new `bind()` |
| `cargo test --workspace`, clippy | All pass except the same environmental `confine` test; clippy clean |
| S4S report against `.seikika/results.json` | No regression after splitting two functions that `short-functions` caught |
