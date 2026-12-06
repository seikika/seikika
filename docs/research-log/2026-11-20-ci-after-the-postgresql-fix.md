---
date: 2026-11-20
commit: db74444411
---

# CI after the PostgreSQL fix

**Context:** run 12, `807ff7a`

M2 acceptance passes in CI for the first time; the new `report-action` job passes end to end (builds seikika from source, creates a pilot baseline, then passes the ratchet). M3 acceptance then failed at its revocation poll: a response without `scorecards` raised a KeyError; the poll now treats it as "not yet" and prints the body (`e420a0b`). `ci.yml` history on main: 11 of 12 runs failed (only run 1, M0, passed)
