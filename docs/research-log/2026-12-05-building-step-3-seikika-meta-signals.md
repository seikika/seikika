---
date: 2026-12-05
pr: 341
commit: e5f4fcf8a8
---

# Building step 3: seikika-meta-signals

| Check | Result |
|---|---|
| The tool against the old describer on `.seikika` and the two portals it describes | 293 signal values compared, 0 differences, no record missing |
| S4S `seikika report -o web` before and after the split | All 1185 `meta.*` values on 410 entities equal |
| S4S report against `.seikika/results.json` | No regression; `crate:seikika-meta-signals` and `connector:seikika/meta-signals` new at gold. The first run regressed 51 entities until S4S's fixtures moved the signals into `fixtures/meta-signals.ndjson`, and warned on every `portal` record until federation discovery left self-mapped `portal` records alone |
| `seikika report examples/github-org-federation/public.yaml --skip github-org -o web` (the pages path, without the GitHub API) | The organization's portal and rubrics carry their `meta.*` signals from the tool |
| `cargo test -p seikika-meta-signals` | Unit tests and three CLI tests that run the binary on a fixture portal |
| `seikika validate` and `seikika test` on `.seikika`, `packages/meta-scoring/tests` and the organization example | 0 errors; 210, 6 and 22 passed |
| `pnpm --silent verify:package meta-scoring` | Five stages pass, with `PLAYWRIGHT_CHROMIUM_EXECUTABLE` set to the container's Chromium |
| `cargo test --workspace --no-fail-fast`, clippy, `validate-parity.py`, `check:coupling`, `bats tests/shell` | All pass except the environmental `confine` test; clippy clean; 50 checks, 0 mismatches; 0 coupling findings |
