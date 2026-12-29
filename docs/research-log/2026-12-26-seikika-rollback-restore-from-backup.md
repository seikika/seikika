---
date: 2026-12-26
---

# Seikika rollback: in-place downgrade vs restore-from-backup, 10k (with the PR #900 fix)

**Layer:** operator SDLC (lived experience). Reported, not a scored rule.
**Build under test:** effort head b6de8913 (`seikika 0.19.0`, includes PR #900) as the upgraded
version; rolled back to the released `seikika 0.19.0`. Same OpenFGA sidecar throughout.
**Harness:** `experiments/backstage-compare/rollback-exec.py`. Raw result:
`/mnt/project-files/backstage-effort/lifecycle/rollback-10k.json`.

## What was tested

The operator question: I upgraded, something is wrong, can I get back to the version I was on? Load a
10k catalog and a runtime canary on the released old binary, take a pre-upgrade `pg_dump`, upgrade to
the new binary (naive, which works — see the
[upgrade log](./2026-12-26-seikika-in-place-upgrade-execution.md)), then try the ways back:

1. **in-place downgrade, nothing extra** — put the old binary back on the upgraded database;
2. **in-place downgrade with `SEIKIKA_REPLACES_POLICY`** — authorize the policy replacement;
3. **restore-from-backup** — restore the pre-upgrade dump and start the old binary on it.

Measuring (1) and (2) separately isolates the policy guard from whether the newer schema (migration
0011, history trimming) stops an older binary.

## Result

| Path back | Comes ready? | Downtime | Catalog/canary/authz |
|---|---|---|---|
| In-place downgrade, no variable | **no** — policy warning | — | — |
| In-place downgrade, `SEIKIKA_REPLACES_POLICY` set | **yes** | 1.09 s | all pass |
| Restore-from-backup | **yes**, on its own (no variable) | 1.20 s | all pass |

## The newer schema does not block the old binary — only the policy guard does

The in-place downgrade with nothing extra stalls with a policy warning: the old binary computes a
different policy digest than the one the new binary published, and is not authorized to replace it.
When the downgrade is restarted with `SEIKIKA_REPLACES_POLICY` set to the active hash the warning
names, **the old binary comes ready in 1.09 s with the catalog, canary and authorization all intact** —
even though the database carries migration 0011 (history trimming) and the extra tables the new binary
added, which the old binary does not know. So **migration 0011 does not stop the older binary**; the
only gate on an in-place downgrade is the policy guard, and it is satisfiable with the one variable.
(An earlier draft reported the in-place downgrade as simply unsupported and guessed 0011 might be a
second blocker; the with-variable run shows it is not. The guess was wrong, corrected here.)

Restore-from-backup remains the clean path that needs nothing extra: the restored dump carries the old
published policy and schema, so the old binary matches the stored policy, comes ready on its own, and
the schema reverts to the old shape.

So there are two ways back, and the operator rule is: an in-place downgrade needs
`SEIKIKA_REPLACES_POLICY` (the warning names the hash); restore-from-backup needs nothing but the dump.
It loses everything written after the dump, which the in-place downgrade keeps.

## Backstage asymmetry (noted, not executed)

Only Backstage v1.58.0 is installed, so there is no older build to execute a downgrade against.
Backstage's schema changes are forward Knex migrations with manual rollback steps per release
(`upgrade.py` scores ~1.5 manual steps per release).

## A bug this benchmark caught (process note)

Two instrumentation bugs were caught by cross-checks and fixed: (1) an earlier harness did not stop the
old binary before the upgrade, so no real upgrade ran — exposed by a schema-diff invariant; (2) the
warning parser missed the policy warning because the fixed-head logs wrap field names in ANSI colour
codes, which briefly hid that the in-place downgrade's only blocker was the policy guard — exposed by
reading the server log directly. Lesson: keep cross-checkable invariants, and read the raw logs before
asserting a cause.

## Limits

- One released version pair (released 0.19.0 ↔ fixed head), single instance.
- "Comes ready and serves correctly" is what the with-variable in-place downgrade showed in this test;
  running an older binary on a newer schema is still best treated as use-with-care, with
  restore-from-backup the clean path.

## Reproduce

```
cd experiments/backstage-compare
set -a; . /tmp/bc/env.sh; set +a
export SEIKIKA=…/target/release/seikika \
  SEIKIKA_OLD=/tmp/bc/seikika/v0.19.0-released/seikika-cli-x86_64-unknown-linux-gnu/seikika \
  SEIKIKA_OLD_OPENFGA=/tmp/bc/seikika/v0.17.0/openfga SEIKIKA_OPENFGA_BIN=/tmp/bc/seikika/v0.17.0/openfga
python3 rollback-exec.py /tmp/bc/catalogs/n10000 out.json
```
