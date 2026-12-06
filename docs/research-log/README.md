# Research log

How the design research was done and what was verified by hand, so parallel agents can reproduce,
extend or challenge it. This is the maintainer SDLC's record of hands-on checks.

Each entry is one file in this directory, named `YYYY-MM-DD-slug.md` for the day the work was done.
Filenames sort by date. This page does not list the entries: a list in one file is the line two
branches would both append to. Browse the directory, or search it:

```sh
ls docs/research-log | tail -20                     # the latest entries
grep -ril 'openfga' docs/research-log               # entries that mention a tool
git log --diff-filter=A --format=%h -- docs/research-log/2026-11-20-scale-profile.md  # who added one
```

## Add an entry

```sh
python3 scripts/research-log.py new "What was checked"   # prints docs/research-log/<today>-<slug>.md
```

Write what was run, from where, with which versions, and what it showed. Label secondary or
unverified claims, and link the design doc or decision it supports. Add `pr: <number>` to the
front matter once the pull request has one. To correct an entry, edit that entry's file; to record
a later check, add a new entry that links the earlier one.

```markdown
---
date: 2026-12-06
pr: 387
---

# What was checked

The command, the versions, the result.
```

`python3 scripts/research-log.py check` runs in CI. It fails when a filename or the front matter is
malformed, the front matter's `date` differs from the filename, an entry lacks one `# Title`, a
relative link does not resolve, or `docs/research-log.md` exists again.

## Reference pages

- [environment.md](./environment.md): blocked hosts and what worked from cloud sessions.
- [primary-sources.md](./primary-sources.md): sources read from their repositories, not search
  excerpts.
- [rerun.md](./rerun.md): commands to re-run the plugin, skill and OpenFGA checks.

## History

Until 2026-12-06 the log was one file, `docs/research-log.md`. Its 232 entries were copied into
this directory unchanged apart from link paths. Entries that did not state a date take the date
of the commit that first added them; every migrated entry records that commit, and its pull request
where one exists. The format and the comparison with towncrier, changesets and Jekyll are
[design/research-log-files.md](../design/research-log-files.md) (D01M94B8SPAKTTEG6RPF0DBZXRV).
