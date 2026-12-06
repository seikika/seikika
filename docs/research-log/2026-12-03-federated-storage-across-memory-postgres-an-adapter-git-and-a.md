---
date: 2026-12-03
pr: 339
commit: 8c63516931
---

# Federated storage across memory, Postgres, an adapter, git and a bucket

`scripts/federation-storage-acceptance.py` on Linux with PostgreSQL 16, OpenFGA from
`scripts/ci-tools.sh`, git and Python 3 built `examples/federated-storage` (six portals: Postgres,
memory, a SQLite store adapter, a git repository, a bucket read by a command) and passed 23 of 23
cases in five consecutive runs. Measured: a Postgres change visible in payments after 0.57s, the
division 2.02s and the company 2.86s with a 2s refresh per hop; a new git commit in 2.10s; a group
removal in the parent effective in 0.52s; an unchanged report answered 304 in a median 1.0 ms;
60 children of 400 services (9.6 MB) plus a remote git clone and a command source accepted 1.9s
after start, with a 7.4 MB composed report served in a median 660–740 ms at 336–382 MB RSS. An in-place
Postgres restore from version 6 to 3 was refused as rewound until the child published 7.

While Postgres was stopped, the payments server answered no read within 5s: each read waits for
a pool connection before `coherent_read` can compare permission revisions, and sqlx's acquire
timeout defaults to 30s. The division kept the last publication and recovered when Postgres
returned. Recorded as a limit in [federated storage](../design/federated-storage.md) §10.

`cargo test -p seikika-store --test contract` (with `SEIKIKA_TEST_DATABASE_URL` set to a
disposable database) held memory, the SQLite adapter and Postgres to the same inputs and versions
for one write script, 6 of 6. A first harness run hung on an oversize command source: the
process blocked on a full stdout pipe while the reader waited for stderr; stderr is now drained
on its own and the child killed at the size limit. A review of the staged change found that a
cancelled adapter call left the next call reading its answer; the new contract test
`a_call_cancelled_before_its_answer_does_not_hand_that_answer_to_the_next_call` failed on the
reviewed code (it read version 99, the late snapshot answer) and passes on the fix. [Decision](../decisions/D01M8WVY9E7G9NKSNS232FAKY7T.md)
