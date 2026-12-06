---
date: 2026-12-04
pr: 361
commit: e88ff08aeb
---

# Building steps 1 and 2

Checks run on the long-running branch after the core began declaring and feeding the model kinds:

| Check | Result |
|---|---|
| `cargo test --workspace` | All pass except `confine::tests::a_confined_connector_cannot_read_a_sibling`, which fails the same way on the unchanged base in this cloud container |
| `cargo clippy --all-targets -- -D warnings` | Clean |
| `seikika validate` on every manifest in the repository | 0 errors, apart from three files named `seikika.yaml` that are not manifests (an assessment and two comparison records), unchanged |
| Reference portal: `seikika validate`, `tools/validate.py`, `tools/reference.py --check`, `crates/seikika-derive/tests/reference.rs` | Pass; byte-for-byte outputs unchanged |
| `scripts/validate-parity.py` | 47 checks, 0 mismatches |
| `seikika test` on `.seikika`, `packages/meta-scoring/tests`, the nested-monorepo runtime and the GitHub organization portal | 210, 6, 2 and 22 passed |
| S4S report against `.seikika/results.json` | No regression after `describe portal` left out the core's own declarations (first run: 402, 379 of them the reserved kinds' fields counted again in the two described examples) |
