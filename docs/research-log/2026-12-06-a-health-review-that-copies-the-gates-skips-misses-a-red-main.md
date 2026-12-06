---
date: 2026-12-06
---

# A health review that copies the gate's skips misses a red main

- **What happened:** two fresh sessions reviewed this repository's health at `7abe719`, one with any
  method but Seikika and one with Seikika. The Seikika session ran `seikika report` with the gate's
  `--skip runner,github-actions`, as the `report` skill showed, and listed CI reliability and speed as
  not assessed. The other session read the same history with `gh api` and found two scheduled
  workflows red on `main`.
- **The connector catches it:** on this branch's build, a report without `--skip github-actions`
  (`GITHUB_TOKEN` set) took 25.8 s for that connector and failed `main-not-stuck-red` for
  `.github/workflows/release-retrospectives.yml` with "4 failures in a row on main", citing runs
  47098873602 to 47682424193. So the review missed it because of the skip, not because Seikika
  lacks the rule.
- **What changed:** the ratchet's verdict now ends with one `not checked:` line per skipped connector
  that rules read. With the gate's skips on this portal it prints `--skip github-actions leaves 108
  rule outcome(s) unknown in maintainer-ci-reliability, maintainer-ci-speed` and `--skip runner
  leaves 60 rule outcome(s) unknown in maintainer-crate`: the 168 unknowns the review saw, now named.
  The `report` skill now says a health review should keep both connectors.
