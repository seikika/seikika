---
date: 2026-12-31
---

# SQL rollout

I checked the maintainer checkout and served portals on Linux x86-64 with
Rust 1.97.0. The [runbook](../design/sql-readiness.md) separates local
evidence from deployment decisions. No customer portal, credentials or
remote production data were used.

## Inventory before deeper review

I pinned the starting revision to `96419a66`. The inventory was
`seikika sql --tables`. For every key, I counted lines mentioning that exact
name with `rg -F -c` in `crates/seikika-cli/src/sql/tests.rs`,
`crates/seikika-cli/tests/sql.rs` and `scripts/tool-panels-acceptance.sh`.
Only fixed relation names appear in this inventory. Generated `byo.*`
schemas depend on the operator. A string match can occur in a negative test
or a comment. An indirect call can leave no match.

| Relation | Matching lines |
| --- | ---: |
| argocd.applications | 2 |
| catalog.entities | 5 |
| catalog.records | 1 |
| catalog.relations | 1 |
| catalog.services | 5 |
| evidence.observations | 1 |
| evidence.results | 1 |
| federation.assessments | 0 |
| federation.entities | 4 |
| federation.levels | 1 |
| federation.panels | 3 |
| github.branch_protection | 6 |
| github.repositories | 1 |
| standards.assessments | 2 |
| workspace.files | 4 |

Child assessments came first because they combine the only missing direct
reference with authorization-sensitive details and cross-portal subject
IDs. Tests now cover the same ID in two children, repeated IDs, totals,
redaction, pagination and mismatched snapshots. The subsequent review
focused on migration, process grants, resource limits and query costs.

## What I checked

- `cargo test --locked -p seikika-cli --bin seikika --test sql` exercised
  170 unit and 20 integration tests. Clippy checked all targets for that
  package with warnings denied. `bats tests/shell` passed all 99 cases with
  Helm 3.18.6 and Ruff 0.14.0 available. I checked the M3 script with
  ShellCheck, shfmt and the repository's shell skill.
- OSV Scanner scanned the 663 locked packages offline using both the pinned
  RustSec data and revision `914170b046dce1b363295ec680432d74a58fcdbf`.
  Both runs had zero findings after the existing filters. They filtered five
  records across four unmaintained-package notices. I corrected the dependency
  paths in two rationales. This scan cannot detect unpublished problems.
- I reran `seikika derive examples/reference-portal` with a temporary output
  directory. The expected tree and authorization tuples matched byte for
  byte. Offline DataFusion replay of three SQLite captures retained the
  passing Payments verdict, 9,389 tracked paths in the original snapshot and
  an unknown branch check with exit 1. Each replay spent zero HTTP reads.
- I executed the CLI guide's batch, external-source and migration commands.
  They returned 21 entities and the Payments owner, a Payments score of 2,
  and matching passing legacy rows. Changing the replacement to return 0
  exited 2 and left the new file absent. A separate fixed `psql -XAt`
  command returned a JSON array from PostgreSQL 17.12 on a private Unix
  socket. Its typed boolean joined to the Payments service, passed and
  replayed after shutdown. I did not run Steampipe or StackQL with a cloud
  account. GitHub and Argo CD tests used stand-ins.
- I verified the CLI catalog fingerprint with `node npm/site/scripts/check-cli-docs.mjs`.
  I built a focused Starlight project with the checkout's page, loader,
  components, content schema and Markdown processor. Next used the checkout
  CLI. Stable used the checksum-verified 0.14.0 CLI in the tracked release
  inventory. The initial Markdown heading left a dangling table of contents
  link on Stable. A heading inside the availability check fixed it. The
  second render included migration on Next and omitted it on Stable.
  This check covered the CLI page only.

## What changed after testing

- I ran `scripts/m3-acceptance.sh` with PostgreSQL 17.12, OpenFGA and
  disposable state. The first run found a zombie after shutdown in the
  container. Running with `tini -s -- bash scripts/m3-acceptance.sh` let
  the existing shutdown check observe both processes exit. The notification
  test then read a channel before its worker settled. I moved the two final
  assertions after the existing wait and checked that the redirect received
  one request. All 13 steps passed, including SQL redaction and personal
  token revocation. Both replicas enforced the permission change after
  3.81 seconds against the suite's 60-second target.
  `scripts/tool-panels-acceptance.sh` also passed with local stand-ins.
- Six additional CLI targets covered 58 cases in assess, describe, evidence,
  federation_threats, ratchet and replay_inputs. One case failed because
  the container mounts a synthetic `.git` directory at `/tmp`, even after a
  test removes its own repository. Repeating that case with a fresh
  `TMPDIR` under `/dev/shm` passed.
- I copied the SQL portal into a fresh temporary consumer and vendored
  `packages/meta-scoring` there with inherited reviews enabled. I ran
  `seikika report` with `--skip seikika-languages -o failures`. Findings
  led to field descriptions, per-rule pass and fail assertions, a partial
  fixture for both intermediate levels, more specific repairs, freshness
  and refresh declarations and clearer rubric examples. The new partial
  fixture exposed a nondeterministic tie in the integration test. I added
  outcome to its sort key and repeated the test three times.
  The final consumer had 13 outstanding process findings for the charter,
  feedback and local reviews of the portal, rubric and cards. The team
  must supply its own judgments. I did not opt the focused portal into the
  full package or claim those checks passed.
- `seikika test .seikika/sql` passed all 16 expectations. The live gate
  returned two passes. The fixture gate passed only the healthy subject
  and exited 1 for the broken, partial and missing subjects. The assessment
  validator caught an overly long subject identifier on first use. The
  probe now follows the v1 schema's 12-character identifier. The assessment
  is fresh and retains the unresolved capacity question.
- The [engine comparison](../../benchmark/sql-followup.json) and
  [batch measurements](../../benchmark/sql-batch-results.json) used the same
  development CLI. I suspended the background compiler jobs for the paired
  trials, verified both control files and checked the binary digests.
  The [CLI guide](../../crates/seikika-cli/README.md#compare-the-sql-engines)
  includes both the initial losses and the follow-up.

## Release checks

I built both CLI revisions with Cargo's locked release profile on the same
four-CPU, 16 GiB host. I copied out each binary before reusing the target
directory. I used the SQLite source archive from `d0ca13b0` with matching
generated assets. Both builds had one code generation unit and thin LTO.
The same development harness launched the release binaries. The
[paired results](../../benchmark/sql-release.json) and
[batch results](../../benchmark/sql-release-batch.json) include their
hashes. All row and request controls passed. DataFusion used more memory
in all four tasks and lost three single-query comparisons.

The release CLI passed the same six checkout probes and the panel and M3
suites with local connector binaries. OpenFGA and PostgreSQL were local.
The permission change took 2.45 seconds on both replicas. These runs
exercise the CLI on this host with the checkout's supporting tools.

I ran 40 batches with Cargo's quick profile during compilation to check
correctness under contention. After both builds finished I ran
[100 release batches](../../benchmark/sql-release-load.json) with four
workers using the same queries. I used `xargs -P 4` with one fresh CLI per
input number and captured stdout and stderr separately. I checked the
ordered arrays against the reference rows, required a complete result
and zero HTTP reads, and required one successful four-query metric per
run. The 95th percentile uses the 95th sorted event. Process startup falls
outside the event. The wall time covers all processes together. This was
a local diagnostic with a warm filesystem.
