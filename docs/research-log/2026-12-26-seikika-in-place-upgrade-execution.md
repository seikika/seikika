---
date: 2026-12-26
---

# Seikika in-place upgrade execution, 10k (with the PR #900 fix)

**Layer:** operator SDLC (lived experience). Reported, not a scored rule.
**Build under test:** effort head b6de8913 (`seikika 0.19.0`, includes PR #900), upgraded *from* the
released `seikika 0.17.0` and the released `seikika 0.19.0` binaries (GitHub release archives). Same
OpenFGA sidecar (v1.22.1) throughout.
**Harness:** `experiments/backstage-compare/upgrade-exec.py`. Raw results:
`/mnt/project-files/backstage-effort/lifecycle/upgrade-0.17-to-fixed.json` and
`upgrade-0.19rel-to-fixed.json`.

## What was tested

A real in-place upgrade: load a 10k catalog and a runtime canary on the old binary, stop it cleanly,
start the new binary on the same database **with nothing extra** (the naive upgrade), and check the
catalog, the canary and authorization survive. A before/after schema fingerprint shows the migration
ran.

## Result

| From → to | Naive upgrade ready on its own? | Ready | Downtime | Catalog/canary/authz | Schema |
|---|---|---|---|---|---|
| released 0.17.0 → fixed | **yes** (no variable) | 0.62 s | 2.85 s | all pass | 50 → 106 cols |
| released 0.19.0 → fixed | **yes** (no variable) | 0.62 s | 2.57 s | all pass | 50 → 106 cols |

Both released upgrades come ready **on their own** — no `SEIKIKA_REPLACES_POLICY` — and migrate the
schema in place (connector, notification and session tables). This matches the production-grade
thread's separate result (10 of 10 upgrades from released 0.17.0 and 0.19.0 passed without the
variable).

## The pre-fix fault is resolved (PR #900)

Earlier this benchmark found that a naive in-place upgrade **never became ready**: the policy digest
covered the core's own reserved kinds (`crates/seikika-model/reserved/kinds.yaml`), whose text changes
between releases, so the stored digest no longer matched the new binary's and the new binary refused to
publish its policy — keeping ingestion up but serving no permissions, with only a `WARN` pointing to
`SEIKIKA_REPLACES_POLICY`. **PR #900 fixes this**: it accepts the digest the released versions wrote, so
an upgrade from a released build no longer needs the variable. Both runs above confirm it.

## Caveat: unreleased builds

PR #900 accepts the earlier digest that the *released* versions wrote. An **unreleased** build whose
`reserved/kinds.yaml` differs from the released one (for example the effort-branch commit d2e9b4f2,
whose `kinds.yaml` blob is `60028c35` versus `c19634de` in released 0.17.0 and 0.19.0) writes a digest
#900 does not whitelist, so a naive upgrade *from* that unreleased build still asks for the variable.
That is an artifact of upgrading from a build that was never released, not something a released-to-
released upgrade hits. (An earlier version of this log mis-attributed that stall to an authorization
change from #876; #876 touches `reads.rs` and `routes.rs`, which are not in the policy digest, so that
was wrong. Corrected after the effort thread's source review.)

## Limits

- Two released version pairs, single instance, single direction.
- Single-instance in-place downtime; a zero-downtime rollout needs more than one instance.
- Backstage cross-version execution is not measured (only v1.58.0 installed); `upgrade.py` scores
  change *size* for both.

## Reproduce

```
cd experiments/backstage-compare
set -a; . /tmp/bc/env.sh; set +a
export SEIKIKA=…/target/release/seikika \
  SEIKIKA_OLD=/tmp/bc/seikika/v0.17.0/bin/seikika \   # or the released 0.19.0 archive
  SEIKIKA_OLD_OPENFGA=/tmp/bc/seikika/v0.17.0/openfga SEIKIKA_OPENFGA_BIN=/tmp/bc/seikika/v0.17.0/openfga
python3 upgrade-exec.py /tmp/bc/catalogs/n10000 out.json
```
