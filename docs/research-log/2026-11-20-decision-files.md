---
date: 2026-11-20
pr: 7
commit: 03df35861c
---

# Decision files

**Context:** D01M7XKEXQH4HG5371629M50E2G

Compared ObjectId (BSON spec, 24 hex, seconds, 5-byte random plus a counter), xid (the same 12 bytes as 20 base32hex), KSUID (27 base62, no counter), UUIDv7 (RFC 9562 §5.7, 36 characters), TypeID (prefix plus UUIDv7) and ULID (ulid/spec, 26 Crockford characters, milliseconds, 80 random bits). ULID wins: string order is time order, two agents mint without a shared counter, and the alphabet is not the hex this repo already uses for hashes. `scripts/decision-id.py --self-test` matches oklog/ulid `TestAlizainCompatibility`: ms `1469918176385` and zero entropy encode as `01ARYZ6S410000000000000000`. Backfill: `git log --reverse -p` on the old table, 98 rows, 30 introducing commits, at most 32 in one second, zero inversions against D1–D98. The day heading on D1–D14 says 2026-11-18; the introducing commit is 2026-11-19T17:09:39Z, and the id uses the commit. Legacy citations were not rewritten. `cargo test -p seikika-connector-workspace` covers a legacy id and a lowercase ULID resolving, and `D999` missing

**Notes:** A question number can still collide. Questions stayed one file
