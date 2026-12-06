---
date: 2026-11-19
commit: 9a9a4bb987
---

# Unmodified OpenFGA over derived tuples

**Checked:** Unmodified OpenFGA v1.22.1 (Postgres datastore) reading derived tuples through a read-only `tuple` view, same experiment (`openfga/run.sh`)

2,000/2,000 checks agree with the SQL permission view; ListObjects 667 = 667; Check p50 2.4 ms, p95 3.6 ms over HTTP; an ownership change is visible after a 2.6 s refresh. Writes, `ReadChanges`, conditions not tested
