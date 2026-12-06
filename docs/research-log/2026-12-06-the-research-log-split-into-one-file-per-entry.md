---
date: 2026-12-06
---

# The research log split into one file per entry

[design/research-log-files.md](../design/research-log-files.md) (D01M94B8SPAKTTEG6RPF0DBZXRV).

- **Split.** A one-off script split `docs/research-log.md` at `6fdca7b` (1,910 lines) into 231
  entries and three reference pages: 100 sections, 130 table rows and the paragraph above the
  table. `python3 scripts/research-log.py check` passed on the result: every name, front-matter
  date and title well formed, and every relative link resolving.
- **Dates and pull requests.** 142 entries named their date. The other 89 took the commit date of
  the first commit on `main` that added their heading, bold name or opening text
  (`git log --reverse -S`, after `git fetch --unshallow`). Before `Toolbox` was tried for `Seikika`,
  three entries traced to the rename in #111 instead of their origin. 152 entries have a pull request;
  the other 79 were pushed to `main` before pull requests were used, which `git log --first-parent`
  confirms for a sample (`27df6ce5`, `44fe19b4`, `ddde8ce1`).
- **Hidden cells.** Twelve table rows had a third cell under a two-column header, which GitHub does
  not render; they are kept as **Notes**. One row's `mise|aqua|pypi` split its cell on GitHub; the entry
  keeps it whole.
- **Links.** Three relative links were already broken in the old file (`site/` before it moved to
  `npm/site/`, and a removed Lighthouse README); they now name the current files. Citations in design docs,
  READMEs, code comments and benchmark entries now name the entry or the directory.
  Decision files and benchmark prompts still name the old path: decisions are not edited, and a
  prompt records what an agent was told.
- **The conflict, once more.** While this change was open, #387 appended *Sandbox code editor* to
  the old file, and merging `main` conflicted on it (modify/delete) and on `.seikika/results.json`.
  The entry became [its own file](./2026-12-05-sandbox-code-editor.md) in the merge.
- **Self-portal.** `seikika report .seikika --skip runner,github-actions --baseline
  .seikika/results.json`: no regressions. The entries and the README are catalogued as `Doc`
  and skipped by `maintainer-docs`, as the old file was; the design doc scores silver; the new
  guard `research-log-one-file-per-entry` is at `guarding`.
- **Industry practice.** towncrier fragments, CPython's `blurb`, changesets and GitLab's 2018
  changelog entries all moved from one shared file to one file per entry for this conflict. The
  `YYYY-MM-DD-title.md` name is Jekyll's post convention. Sources are in the design doc; GitLab's
  later move to commit trailers was read from search excerpts only.
