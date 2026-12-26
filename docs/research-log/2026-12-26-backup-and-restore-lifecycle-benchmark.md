---
date: 2026-12-26
---

# Backup and restore: a lifecycle benchmark beside Backstage

First of the operator-lifecycle benchmarks (install, daily use, upgrades, backup/restore, failures,
sustained load) that give lived experience of running a portal over time. It answers: what must you
keep to bring a portal back, and does a database backup actually carry the portal's state? New harness
script [experiments/backstage-compare/backup.py](../../experiments/backstage-compare/backup.py).
Effort-branch build, not a release; reported alongside the comparison, not a scored rule.

This write-up corrects a first version. Reviewers (the production-grade and effort-branch threads)
rightly asked whether the restored catalog came from the dump or from files on disk, and flagged that
"one dump is the whole backup", "fully authorized" and "derived state is restored" over-claimed. The
run below adds a control and a runtime-only canary to settle it, and the wording is narrowed.

## What was run

Build: effort branch `claude/project-thread-yg2tk3` at **ada101e0** (`seikika 0.19.0`,
embedded UI/report rebuilt), OpenFGA v1.22.1, vs the round-4 Backstage install (v1.58.0, create-app
0.9.5). 10k-component corpus, one 4-vCPU VM, one Postgres 16. Per arm, `backup.py`:

1. Loads the portal. For Seikika it also **ingests a uniquely named canary component at runtime**
   (`backup-canary-<rand>`), so the catalog holds state that is in no file and no generator output.
2. Records a baseline: every owner/component pair equals the corpus (plus the canary for Seikika),
   and an authorization probe passes (anonymous and forged-identity reads refused, the client token
   reads one entity).
3. `pg_dump -Fc` every database the portal owns; records the compressed dump size and the on-disk
   data size (`pg_database_size`).
4. **Control** — restart on empty databases with the catalog source removed. The check *must fail*;
   if it passed, the catalog was coming from disk, not the backup.
5. **Restore** — `pg_restore` the dumps (Backstage keeps its catalog file and config, which are part
   of its backup), restart without reloading, and re-check the catalog, the canary and the probe.

## Result

| Measure | Seikika | Backstage |
|---|---|---|
| databases backed up | **1** (`bench_seikika`) | **13** (`backstage_plugin_*`) |
| on-disk data (`pg_database_size`) | 15.7 MB | **251.6 MB** |
| compressed dump (`pg_dump -Fc`) | **189 KB** | 8.84 MB |
| dump / restore / ready-after | 0.06 / 0.27 / 0.87 s | 1.79 / 2.29 / 2.42 s |
| control detects a lost portal | ✓ (empty DB serves nothing) | ✓ (empty DBs + no file) |
| runtime canary survives restore | ✓ | n/a |
| catalog + probe after restore | ✓ | ✓ |
| **restoredOk** | **true** | **true** |

Both products restore to a working portal, and for both the control confirms that a truly lost portal
(empty databases, source removed) is detected — the check is not passing on leftovers.

## What the control and canary establish

- **Seikika's database dump carries the catalog.** On the empty-database control the portal serves
  nothing (same-catalog, canary and probe all false), and after restore the runtime canary — which
  exists in no file — is present again. So the ~189 KB dump, not anything on disk, holds the catalog.
- **The 189 KB is compression, not missing data.** The database holds 15.7 MB on disk for 10k
  components; `pg_dump -Fc` (zlib) compresses the highly repetitive synthetic records to ~189 KB.
  Not "18 bytes an entry of real data".
- **Derived state and tuples are recomputed, not restored.** On start Seikika recomputes derived state
  from the stored records and republishes OpenFGA's tuples (`crates/seikika-api/src/state.rs`,
  `previous_tuples` is `None`). The dump needs to carry the records; the authorization tuples rebuild
  from them. The earlier "derived state is restored / nothing re-derives" was wrong.
- **Backstage's catalog comes from its file, not the restored database.** Backstage re-reads the
  `file` location on start and reconciles against it, so its database is a processed cache; the
  catalog-after-restore is sourced from the file. The control removed both the file and
  the databases, so this run did not try the restored databases without the file. The 13 plugin databases hold processed and plugin state (search,
  scaffolder, permission, notifications, …), 251.6 MB on disk here.

## What a backup is (neither product is only the database)

- **Seikika:** the one Postgres database (catalog records; it also holds OpenFGA's store, though the
  tuples rebuild from the records) **plus** the portal directory (manifest, authz model) and the
  environment's secrets.
- **Backstage:** the 13 plugin databases **plus** the catalog file(s), `app-config`, and secrets.

## Limits

- The authorization probe is narrow: anonymous and forged refused, client token reads. It does not
  exercise per-user visibility (user A sees X but not Y). "Fully authorized" is not claimed.
- Backstage's catalog-after-restore is sourced from the file by design, so this run does not show its
  *database* catalog restoring; it shows the plugin databases restore and the portal comes back.
- Deterministic; one run per arm at 10k. No fault found — recorded as a strength (one small
  database backup for Seikika), to fold into the scored round once a release carries PR #833.

Raw JSON: project Library `backstage-effort/lifecycle/`.
