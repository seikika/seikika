---
date: 2026-12-25
---

# A portal that notices edited catalog files, and init from catalog files

**Checked by hand** with a debug build, Postgres 16, OpenFGA 1.22.1 and a copy of the repositories in
[examples/backstage-files](../../examples/backstage-files/README.md):

- `seikika init portal --from-catalog repos` wrote nothing, and listed both repositories that define groups. `web`, whose
  file tries to add a member to the administrators' group, was one of them.
- With `--org-from org --admin grace@acme.example`, the portal validated and started unedited. `/v1/me` said `"admin":true`.
- With no `freshness`, a new repository appeared in the API after 1.8 seconds, an edit after 2.0 and a removal after 2.0. One run of each.
- The log repeats the warning about ignored groups at every read, so at every edit.

Where the time and calls went in [setup round 2](../../experiments/setup-ab-2/RESULTS.md), from its command logs: the first add, edit and
remove check took 352 to 380 seconds in each Seikika run.
