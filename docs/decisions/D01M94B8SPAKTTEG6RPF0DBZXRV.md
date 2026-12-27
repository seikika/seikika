---
id: D01M94B8SPAKTTEG6RPF0DBZXRV
decided: 2026-12-06T00:15:12Z
---

# The research log is one file per entry

## Decision Outcome

**The research log is a directory, `docs/research-log/`, with one Markdown file per entry, named
`YYYY-MM-DD-slug.md`.** `docs/research-log.md` was one file that every pull request with a
hands-on check appended to, near the top or at the end of one table. Two open branches that each
added an entry conflicted at the same lines, the way `docs/decisions.md` did before
D01M7XKEXQH4HG5371629M50E2G. A new file is a change no other branch touches.

- **Name.** `YYYY-MM-DD` is the day the work was done, then a slug of the title. Filename order is
  time order. `python3 scripts/research-log.py new "Title"` writes one.
- **Front matter.** `date` (required, equal to the filename's date), `pr` (optional, once the pull
  request has a number) and `commit` (only on entries migrated from the old file: the commit that
  first added them). Nothing else, so the check can hold it.
- **Body.** One `# Title`, then the record as before: what was run, with which versions, and the
  result.
- **No index.** [docs/research-log/README.md](../research-log/README.md) explains the format and
  does not list the entries. A list in one file is the line two branches would both append to.
  The directory listing is the index.
- **Reference pages** that describe the method rather than one piece of work stay undated in the
  same directory: `environment.md`, `primary-sources.md` and `rerun.md`.
- **Migration.** The 231 entries at `6fdca7b`, and one that #387 appended while this change was
  open, were copied out of the old file, not rewritten. An entry dated in
  its heading or row keeps that date; the others take the date of the commit that first added
  them, and every migrated entry records that commit and, where one exists, its pull request.

`python3 scripts/research-log.py check`, run in CI, fails when `docs/research-log.md` exists again,
a name or front matter is malformed, or a relative link does not resolve.

## More Information

**Status:** ✅

**Where:** [design/research-log-files.md](../design/research-log-files.md),
[docs/research-log/README.md](../research-log/README.md)
