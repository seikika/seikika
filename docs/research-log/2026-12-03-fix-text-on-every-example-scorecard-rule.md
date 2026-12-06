---
date: 2026-12-03
pr: 350
commit: 44fe415867
---

# Fix text on every example scorecard rule

Every scorecard rule in the example federations now says how to fix it. Rules must have fix text, because an entity page can't say how to improve without it. `meta-rule`'s `explains-fix` (at least five words naming what to change and where) enforces this for portals that include meta-scoring, and Seikika for Seikika has no failures. The examples had no such check, and 66 of their rules had no `fix`:
- 64 rules in 16 scenarios under [`examples/enterprise-federation/orgs/`](../../examples/enterprise-federation/orgs/);
- 2 rules in [`examples/federated-storage/shared/catalog.yaml`](../../examples/federated-storage/shared/catalog.yaml).

Each fix names the change and where it is made, in the scenario's own terms: the pipeline, repository, registry or GRC tool the rule's facts come from. The same rule copied across package versions keeps identical text, as in `inner-source`, `matrix` and `version-skew`. Checks, levels and names are unchanged. Parsing every file before and after and removing `fix` gives identical documents. Sixteen flow-style rules became block style, which is how Yamark lays out a mapping wider than 80 columns.

[`crates/seikika-org/tests/rule_fixes.rs`](../../crates/seikika-org/tests/rule_fixes.rs) keeps it that way. It counts words the way `explains-fix` does, and has two checks:
- Every scenario is read with `Scenario::parse`, and the test checks the scorecards in each package's and each portal's manifest.
- Each federated-storage portal is loaded with `seikika_model::load::load`, which merges its includes. The test then checks the merged scorecards.

A failure names the scenario or portal, the package or portal, the scorecard, the rule and its word count. On the old `functional.yaml` and `shared/catalog.yaml` both tests failed and named every rule without a fix. The scenario summaries in `expected/` don't carry rule text, so none changed.

| Check | Result |
|---|---|
| `cargo test -p seikika-org` | Pass (37 tests, including the 3 new ones and `every_scenario_holds` against the unchanged `expected/`) |
| `cargo clippy -p seikika-org --all-targets -- -D warnings`, `cargo fmt -p seikika-org --check` | Pass |
| `cargo test -p seikika-cli --test org_full_stack` | Pass (8 tests) |
| `seikika validate` on each `examples/federated-storage` portal | Pass, 0 errors |
| `yamark format --check` on the 17 touched files and on every tracked YAML file | Pass |
| `scripts/check-generated.sh` | Blocked: the STANDARD.md step stops on `maintainer-openssf`, because `scorecard` isn't installed here, and `shellcheck`, `actionlint`, `osv-scanner` and `shfmt` are missing too. Its other steps were run by hand and pass: the maintained-Python roster, the four compiled skills, the CLI reference fingerprint and YAML formatting |
| Ratchet with the missing tools' connectors skipped (`--skip runner,github-actions,maintainer-openssf,maintainer-shell`) | No regressions. The only changes are unknown `actionlint-clean` outcomes and the skipped OpenSSF checks |
| `scripts/federation-storage-acceptance.py` | Not run: it needs OpenFGA and a PostgreSQL 16 server, and neither is in this container. CI doesn't run it |
