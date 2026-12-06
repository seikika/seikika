---
date: 2026-11-28
pr: 194
commit: 54a934cd6b
---

# Shared connector simulation fixtures

Compared the customer inventory rehearsal with the SDK, supervisor and PostgreSQL runners on
main at `43b322dd`. All four start a local Seikika host. The SDK and service-catalog acceptance
runners also start the same Grafana base image with the same dashboard. The inventory rehearsal
now installs the checkout's SDK in a temporary operator directory. The [simulation guide](../../extensions/connectors/operations.md#reuse-an-existing-simulator)
lists the shared helpers and the scenarios that own their own upstream contracts.

- Ran `python3 extensions/connectors/tests/customer_pilot.py --seikika PATH` with the released
  Linux x86-64 v0.2.1 executable (10 conformance checks) and the checkout build (11).
  Both retained three entities through two failed scheduled scans, then added and removed the expected IDs.
- Ran `extensions/connectors/tests/with-grafana.sh` against the real digest-pinned image.
  Python, TypeScript/Node and Go passed 27 wire cases per SDK and 11 host checks per reader.
  Ran `scripts/service-catalog-acceptance.sh` with OpenFGA and Chromium. The shared container
  served Grafana and Prometheus; the Cloudflare and GitHub emulators, catalog API and browser
  assertions passed. Used Go 1.21.13 with VCS stamping disabled for this sandboxed worktree.
- Ran `python3 extensions/connectors/tests/postgres.py` with PostgreSQL 16. All three SDK
  processes refreshed a dashboard. A fresh server recovered it from the database, then the
  suite verified inventories of 1,201 and 1,131 records across paginated reads.
- Ran `python3 extensions/connectors/tests/lifecycle.py`. Failed reports and incomplete
  exports, invalid sessions and supervisor recovery passed. This kernel exercised the
  refusal path for required confinement. A separate cleanup probe confirmed that a failed
  scenario preserves its original exception and stops a child that ignores SIGTERM.
