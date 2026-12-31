---
date: 2026-12-31
---

# Where agents spend steps when they set up a portal

**Conclusion.** Most of what a setup cost came from a long guide that was read more than once, and from scripts that
agents wrote to prove that the portal serves their files. A shorter guide and one command for the proof reduced the
tokens in every run. The number of tool calls overlaps between the old and the new version. This was an exploration
to find causes. It is no DX Benchmark, had no bar set before, and compares nothing with Backstage.

## Method

Fourteen fresh agents of one model each built a shared portal with Postgres, on the machine and with the grader of
[`experiments/setup-signin-ab`](../../experiments/setup-signin-ab/README.md), over a catalog of 70 components in 32
repositories. A wrapper around `docker` recorded each command, its output and its time. "Files" starts from existing
catalog files, and "plain" from repositories without them and a list of teams. The old version is `main` at
c061b08c0. All 14 portals passed the grader.

## Results

Each cell is tokens, tool calls and seconds. About 44,500 tokens are what any agent uses before it starts.

| Start | Old | New, builds in between | New, last build |
|---|---|---|---|
| Files | 103,554 / 15 / 194; 95,210 / 13 / 251; 99,222 / 11 / 267 | 78,953 / 8 / 149; 82,435 / 9 / 125 | 80,265 / 13 / 105; 90,697 / 9 / 99 |
| Plain | 80,391 / 10 / 122; 90,466 / 11 / 109; 88,508 / 11 / 121 | 76,253 / 12 / 281; 75,319 / 7 / 106 | 74,297 / 7 / 95; 73,867 / 9 / 127 |

Every new run used fewer tokens than every old run with the same start.

## Causes, largest first

| What agents did | Why | Change |
|---|---|---|
| Read the guide 1.3 to 1.7 times | It was 29 KB, and their tool cuts long output | The setup guide is a third as long. Upkeep has a page of its own |
| Wrote and corrected scripts that compare the portal with the files | `verify` counted entities and needed an administrator | `seikika verify --sources` |
| Built a second portal to try an edit | The guide told them to edit their own files | A recipe for a copy in memory |
| Read a log with a line for each page file | The pages' own files were logged like requests | Files that are served are logged at debug level |
| Waited after a crash without knowing why | The dead server's lease | The next server takes it over |

## Found while trying the result by hand

- `verify --sources` first asked for the secrets of tools that only panels use. It leaves those connectors out now.
- In a portal whose files define no groups, `orgFrom: []`, the connector never finished reading groups and users, so
  the portal showed two failed reads for good. An empty list is now a complete answer.

## Others who tried it

Three more agents got only the goal, a portal with components, owners, documentation and tool status, and no command.
All three found `seikika init --from-catalog` from `--help` and the output of `init`, and had documentation and panels
with data from stand-ins for the tools. They took 22 to 35 minutes and shared one home directory. That showed a fault:
`serve --stop` went by the portal's name, so one agent stopped the server of another. It now compares the directory.

Two agents saw `cannot run seikika` in the log again and again: the runner starts `seikika` by name, and it was not on
the `PATH`. Connectors now get the directory of the running program as the last entry of theirs.

They also met faults that remain: a panel says that a tool knows nothing of a component when the tool's address is
wrong, the routes for documentation and panels are not in the API guide, and `seikika get` refuses a token that may
only read.

## Limits

Few runs, one model and one catalog. The author designed the changes after seeing the first runs, and four of the new
runs were on builds in between. The old guide marks parts as unreleased that the tested build had, which cost its
agents some reading. Documentation and tool panels in `init`
came after those fourteen runs.
