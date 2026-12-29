---
date: 2026-12-25
---

# Setting up a portal from catalog files, round 4

**Setup.** Ten fresh agents set up a portal over 48 entities, five with Seikika at `6f99a703`, where `seikika install` fetches the connectors and OpenFGA, and
five with Backstage 1.58.0. All ten passed. Seikika lost on tokens and tool calls and won on time. One Backstage run was replaced because the
host's disk was full, and with it tokens and calls would be inconclusive. [Results](../../experiments/setup-ab-4/RESULTS.md) ·
[adjudication](../../experiments/setup-ab-4/ADJUDICATION.md) · [deviation](../../experiments/setup-ab-4/DEVIATIONS.md)

**Checked by script before the freeze**, on Postgres 16: both guides as written, with this machine's paths.

**Found on the way:** a Backstage app takes about 2 GB of disk, so delete finished ones between runs. The agents' runtime hides a command's text from the process list when the command contains
`pgrep` or `pkill`.

**Checked after the round** by CLI and unit tests: under umask 0000 `init` writes nothing that everyone can change, it names an owner that the catalog lacks, and
an unset `PATH` no longer means the working directory when Seikika looks for a program.
