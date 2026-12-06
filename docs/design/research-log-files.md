# Research log files: one entry each

*Status: decided and checked, 2026-12-06 (D01M94B8SPAKTTEG6RPF0DBZXRV). This is the maintainer
SDLC: the research log is where a maintainer records what was run by hand and what it showed. It
follows [decision-files.md](./decision-files.md), which made the same move for decisions. It is
about the box only in that the self-portal scores the log's directory (§5).*

---

## 1. Conclusion

**An entry is a file named `YYYY-MM-DD-slug.md` in `docs/research-log/`, and nothing lists them.**

`docs/research-log.md` had grown to 1,910 lines: 100 sections, a 130-row table and three
reference sections. 203 commits changed it. Almost every pull request with a hands-on check
appended to it, and where two did so in the same place, the second to merge conflicted. Git merges
two changes to different files without asking. It cannot merge two insertions at the same line.

| Question | Answer |
|---|---|
| Where does an entry go? | `docs/research-log/YYYY-MM-DD-slug.md`. `python3 scripts/research-log.py new "Title"` writes it |
| Which date? | The day the work was done. Filename order is time order |
| What metadata? | YAML front matter: `date` (required), `pr` (optional), `commit` (migrated entries only) |
| Is there an index? | No. The [README](../research-log/README.md) explains the format; the directory listing is the index |
| What about the method pages? | `environment.md`, `primary-sources.md` and `rerun.md`, undated, in the same directory |
| What keeps it this way? | `scripts/research-log.py check` in CI |

## 2. What others do

Each project below hit the same conflict on a shared changelog or log and moved to one file per
entry.

| Practice | Layout | Name carries | Index | What we take |
|---|---|---|---|---|
| towncrier news fragments (Twisted, pytest, pip, PyInstaller) | `changelog.d/` or `newsfragments/`, one small file per change | the issue or PR number and a type, e.g. `123.feature.rst` | Built at release by `towncrier build`, which deletes the fragments | One file per entry. A check in CI |
| CPython `blurb` | `Misc/NEWS.d/next/<section>/`, one file per change | date, a nonce and the issue | Built at release | A helper that writes the file, so nobody hand-names it |
| changesets (this repository's npm packages) | `.changeset/<random-words>.md` | a random name | Consumed into `CHANGELOG.md` at release | Front matter for metadata, Markdown for the body |
| GitLab, 2018 to 2021 | `changelogs/unreleased/<branch>.yml` | the branch | Compiled at release. GitLab later replaced the files with commit trailers | The conflict is real at scale; a per-entry file removes it |
| Jekyll and Hugo posts | `_posts/YEAR-MONTH-DAY-title.md` | the date, then the title | Generated pages | **The name.** Readable, unique enough, sorts by date |
| Architecture decision records (Nygard; adr-tools; MADR) | `doc/adr/NNNN-title.md` | a sequence number | Often a hand-kept list, which conflicts | Not the number: two branches take the same next one. This repository's decisions use ULIDs for that reason |

Three things differ from a changelog. The log is never "released", so nothing compiles the entries
and nothing deletes them: the files are the record. Entries are cited by title from design docs,
code comments and decisions, so the name should be readable, which a random changeset name is not.
And the date is the work's, not the release's, so it belongs in the name, as it does for a blog
post.

A ULID, as for decisions, would also avoid collisions. Decisions are cited by id in prose and
checked by `cited-decisions-exist`; log entries are cited by path. Two entries with the same date
and title are rare, and Git reports them as an add/add conflict on one file rather than a silent
merge, so the date and slug are enough.

## 3. The format

```markdown
---
date: 2026-12-06
pr: 387
---

# The title

What was run, from where, with which versions, and what it showed.
```

`check` enforces: the filename pattern; front matter with only `date`, `pr` and `commit`; `date`
equal to the filename's date; one `# ` heading, first; relative links that resolve; and no
`docs/research-log.md`. It does not judge the prose. The writing rules for the old file apply
unchanged (AGENTS.md, *Verify what you can*).

`pr` is optional because a branch does not know its number until the pull request is opened. Add
it then, or leave it: `git log` on the file finds the commit and its pull request.

## 4. The migration

`docs/research-log.md` at `6fdca7b` was split by a one-off script, not by hand.

| Source | Became |
|---|---|
| A `##` or `###` section | One entry; the heading, without its date, is the title |
| A row of *Hands-on verifications* | One entry. A bold name in the first cell is the title and the rest of that cell is **Context**. A first cell with no bold name is kept as **Checked** under a short title. The second cell is the body. Twelve rows had a third cell that the two-column header never showed on GitHub; it is kept as **Notes** |
| The paragraph above that table | One entry |
| *Environment constraints*, *Primary sources read locally*, *How to re-run the verifications* | `environment.md`, `primary-sources.md`, `rerun.md` |

| Field | Value |
|---|---|
| `date` | The date in the entry's heading or row. Otherwise the commit date of the first commit on `main` that added the heading, the bold name, or the first 80 characters of the body (`git log --reverse -S`), with `Toolbox` tried for `Seikika` so the rename in #111 does not hide an older origin |
| `commit` | That commit |
| `pr` | The pull request of the first commit on `main`'s first-parent chain that contains it. 152 of 231 entries have one; the rest were pushed to `main` before pull requests were used |

Bodies were copied, not rewritten. Relative links gained one `../`, since the entries sit one
directory deeper. Three links that were already broken in the old file were pointed at the files'
current paths (`site/` moved to `npm/site/`, and the Lighthouse evidence README became a page).
Citations elsewhere in the repository that named a section, such as *Scale profile*, now link the
entry. Records published as written, such as benchmark prompts, still name the old path; they
describe what an agent was told, not where to look now.

## 5. The self-portal

The old file was in `policy.historicalDocs`, so the design-doc rules (`maintainer-docs`) skipped
it. Entries are past records too, so the scorecard skips `docs/research-log/` by prefix, the way it
skips `docs/decisions/`. The workspace connector still catalogues every entry as a `Doc`.

## Sources

- towncrier: [towncrier.readthedocs.io](https://towncrier.readthedocs.io/) and its repository
  [twisted/towncrier](https://github.com/twisted/towncrier); PyInstaller's
  [changelog entries](https://pyinstaller.org/en/stable/development/changelog-entries.html) guide;
  the pytest-dev proposal
  ["using towncrier for merge-friendly changelog management"](https://www.python.org/pipermail/pytest-dev/2017-March/004043.html), March 2017.
- CPython: ["New workflow change: Welcome to blurb"](https://www.python.org/pipermail/python-dev/2017-June/148417.html), python-dev, June 2017.
- GitLab: ["How we solved GitLab's CHANGELOG conflict crisis"](https://about.gitlab.com/blog/solving-gitlabs-changelog-conflict-crisis/),
  July 2018; the later move to trailers is gitlab-com/gl-infra/delivery
  [issue 1564](https://gitlab.com/gitlab-com/gl-infra/delivery/-/issues/1564) (read through search
  excerpts only, so secondary).
- Jekyll: [Posts](https://jekyllrb.com/docs/posts/), the `YEAR-MONTH-DAY-title.MARKUP` convention.
- Changesets: [changesets/changesets](https://github.com/changesets/changesets), used here in `.changeset/`.
- ADRs: Michael Nygard, "Documenting Architecture Decisions", 2011; [npryce/adr-tools](https://github.com/npryce/adr-tools);
  [MADR](https://github.com/adr/madr).
- This repository: [decision-files.md](./decision-files.md) (D01M7XKEXQH4HG5371629M50E2G), and
  `git log -- docs/research-log.md` (203 commits from 2026-11-19 to 2026-12-05).
