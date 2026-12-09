# Friction reports: one GitHub issue per Friction-Key

*Status: decided, 2026-12-06 (D01M96BRJD6A4VTSAFRW5QRPRPT); repository-health findings added
2026-12-07 (D01M974GY521ZQJ5WYY5BY2P3E1, §6). This is maintainer process, in all four SDLC layers:
how a person or an agent who loses time in Seikika's development loop reports it, so the next
session finds the report instead of filing it again. It is about neither the box nor a tool.
`scripts/friction.py` is the supported path; it calls `gh api` and nothing else.*

---

## 1. Conclusion

**Report friction as a GitHub issue labelled `friction`, whose body starts with a
`Friction-Key: AREA/slug` line. Look the key up first: if an issue has it, add your evidence there.**

Before this standard, agents met the same problems session after session. A cloud session cannot
download bats, a helper aborts a merge, a check stops with a traceback. Each session worked around
the problem and the next met it again. Issues #313–#318 show that the reports that did reach the
tracker were useful: each named a command, quoted its output, gave evidence and proposed the
smallest fix. Nothing stopped two sessions from filing the same problem twice, and nothing gave a
second sighting a place to go.

| Question | Answer |
|---|---|
| What counts as friction? | Anything in the loop that cost time: a failure, a misleading message, a missing guide, a slow step, a workaround you had to invent. A defect in Seikika's product behaviour can be friction too |
| How do I report it? | `python3 scripts/friction.py report --key AREA/slug --layer LAYER --title "…" --body-file FILE`. People can use the *Developer-experience friction* issue form |
| How are duplicates avoided? | The key. `report` lists every `friction` issue, open or closed, and matches the key exactly before it opens anything (§4) |
| What does a second sighting do? | It adds a comment that starts *Seen again.* with its evidence. `find` counts the issue and the comments that start *Seen again.* or *Recurred after the fix.* as sightings. 👍 reactions cannot count them: GitHub keeps one per login, and agent sessions often share one |
| What if the fix did not hold? | An issue closed as completed is reopened with the new evidence. One closed as not planned stays closed and gets the comment |
| Which labels? | `friction`, one `area:` and one `layer:` (§3). `report` applies them; `audit --fix` sets them on issues opened from the form |
| What shows conformance? | `mise run friction:audit` finds no issue without a key, layer or matching labels, and no key open twice. `mise run check:friction` (in `mise run check`, so in CI) keeps the script, the issue form and this page's tables in agreement |
| Who owns it? | Seikika's maintainers, who triage the issues (§5). Changes to the script and the form are reviewed like any CI change |

## 2. What others do

| Practice | How duplicates are found | What we take |
|---|---|---|
| Rust's issue triage (rust-lang/rust) | Prefixed labels: `A-*` area, `C-*` category, `T-*` team, plus `I-*`, `P-*` and `S-*` | Prefixed label families, one family per question a triager asks. `area:` and `layer:` here play the parts of `A-` and `T-` |
| Kubernetes label sync | `kind/`, `area/` and `sig/` families. `triage/duplicate` "Indicates an issue is a duplicate of other open issue" | Families, and a duplicate label applied by a person. Here `report` applies the existing `duplicate` label when it loses a race |
| Sentry fingerprint rules | Events with the same fingerprint are one issue: "a fingerprint is assigned and it overrides the default grouping entirely" | **The key.** A chosen fingerprint groups sightings, not text similarity. The reporter names the component and the symptom, so two sessions describing the same failure differently still collide |
| GitHub issue forms | A form's `labels` are static, and its answers are converted to Markdown in the body | A form for people that applies `friction`, asks for the key and the layer, and leaves the derived labels to `audit --fix` |

Full-text search alone was rejected. Two descriptions of one failure rarely share their words, and
the issue list returns every issue that exists, where search returns what its index matched. `find --similar` still runs a search on the
slug's words, as a hint for a reporter choosing a key.

## 3. The key and the labels

A key is `AREA/slug`. The slug has 3–60 lower-case letters, digits and hyphens, and names the
component and the symptom: `tools/ci-tools-reinstalls`, not `tools/my-session-problem`. Choose the
key a second reporter would choose. Look for nearby keys with `find --similar` first.

| Label | Meaning |
|---|---|
| `area:cli` | The seikika binary: its commands, flags and messages |
| `area:ci` | GitHub workflows and composite actions |
| `area:tasks` | mise tasks and the task-runner package |
| `area:tools` | Installing and pinning third-party tools |
| `area:helpers` | Maintainer scripts: sync, local review, decision ids, research log |
| `area:checks` | Repository checks, rehearsals and the ratchet |
| `area:build` | cargo, pnpm and generated files |
| `area:environment` | Cloud sessions, sandboxes and network access |
| `area:docs` | AGENTS.md, design docs and skills |
| `area:code` | Seikika's own source: a bug or a risky pattern in a crate, package or script |
| `area:security` | Supply chain, advisories, secrets and authentication |
| `area:tests` | Test suites, fuzzing and coverage |

| Label | Meaning ([docs/sdlc.md](../sdlc.md)) |
|---|---|
| `layer:maintainer` | Building and verifying Seikika itself |
| `layer:package-author` | Proving and versioning standards and connectors other teams reuse |
| `layer:operator` | Choosing standards and gates for a portal |
| `layer:user` | Building apps on portal evidence and actions |

`python3 scripts/friction.py labels` creates these labels, `friction` and `health` (§6), and corrects their
colour and description. It leaves every other label alone. The tables above are checked against
the script by `scripts/test_friction.py`.

## 4. Reporting

1. **Write the body**: what you ran and what it printed, the evidence (commit, environment, how
   often), the workaround, and the smallest improvement. The format of #313–#318 is the model. Leave
   out personal details and private transcripts; a session name is enough.
2. **Choose the key and the layer**, then run `report`. It lists every issue labelled `friction`
   through the list endpoint, not search, so an issue opened a moment ago is included. Then:
   - an open issue with the key gets a *Seen again* comment with your body;
   - otherwise, the latest issue closed as completed is reopened, then gets a *Recurred after the
     fix* comment. The comment is always the last call, so a retry after a failure part-way posts
     it once;
   - otherwise, the latest issue closed for another reason gets the comment and stays closed;
   - otherwise a new issue is opened with `Friction-Key:` and `Layer:` lines above your body, and
     the three labels.
3. **Races.** Two sessions can both find nothing and both open an issue. After opening, `report`
   looks again. If an earlier issue has the key, it closes its own as not planned, with the
   `duplicate` label and a *Duplicate of #N* comment, and adds the sighting to the earlier one.
   If the close fails after the comment, a retry still comments once on the earlier issue, and
   `audit` reports the loser that stayed open.
   GitHub's interface also offers *Duplicate* as a closing reason. Its REST value was not verified
   from this environment, so the script uses `not_planned` with the label.
4. **`--dry-run`** prints what `report` would do and writes nothing.

`report` does not judge whether two keys describe the same friction. A maintainer who finds two
does what Kubernetes does: closes the later issue as a duplicate of the earlier one, with the
`duplicate` label and a *Duplicate of #N* comment. Lookups pass over closed duplicates while a key
has another issue. When a key's only issue is a closed duplicate, its sightings follow that comment
to #N, so the merged key never gets a fresh issue.

## 5. Triage

Triage follows the DX benchmarks' friction rule ([dx-benchmarks.md](./dx-benchmarks.md) §4): each
item is fixed, deferred or rejected, with a reason.

| Outcome | What the issue shows |
|---|---|
| Fixed | Closed as completed by the pull request that fixes it (`Fixes #N`). A later sighting reopens it |
| Deferred | Open, with a comment saying why and what would change the answer |
| Rejected | Closed as not planned, with the reason. A later sighting adds evidence but does not reopen it |

A benchmark's friction list files one issue per item, with the benchmark's id in the evidence.
Upstream tool friction, such as a bug in mise or ruff, gets an issue here too if something in this
repository could avoid it. Otherwise report it upstream. Facts about the environment, such as a
blocked host, go in [environment.md](../research-log/environment.md). The friction they cause goes
here, under `area:environment`, if the repository could route around it.

## 6. Repository-health findings

**A defect or gap that a review found and no check catches yet is a GitHub issue labelled
`health`, whose body starts with `Finding-Key: AREA/slug` and `Layer: LAYER`.** File it with
`python3 scripts/friction.py report --kind health …`. The key, the areas, the layers, sightings,
reopening and races are the friction rules above, in a namespace of their own: a `Finding-Key` is
looked up only among `health` issues.

For a health review, `report --kind health --severity high` records the reviewer's assessment
in the issue body or sighting comment. Accepted values are `critical`, `high`, `medium`, `low`
and `informational`. The stable finding key still controls deduplication. For security reviews,
follow [the disclosure policy](../../SECURITY.md) and use the public tracker for published
advisories and release verification work.

Friction is time lost in the loop. A health finding is something wrong with the repository that a
review noticed: a hollow fuzz target, a secret compared in non-constant time, a broken link. A
review that costs real tokens, such as a repository-health review or a DX Benchmark arm, files each
finding that nothing else will raise again.

| Found by | File it? | Why |
|---|---|---|
| A scorecard or a stored assessment | No | The ratchet reports it on every run. In the repository-health A/B (2026-12-07), the Seikika arm raised 10 of its 12 findings again, because they came from scorecards |
| A free review: reading code, running tools by hand | Yes | The same method raised 8 of its 18 findings again, and a real bug from round 1 was dropped in round 2 though the code had not changed |
| Time lost while running the loop | As friction (§4) | Friction keeps its own label and triage |

**Write the body** as for friction: what was found and where (file and line, command and output,
commit), why it matters, the smallest fix, and whether a check could catch it.

**Fixing one.** First confirm it still reproduces on current `main`; this repository moves fast,
and a finding another change fixed is closed as completed with the commit that fixed it. Prefer a
fix that adds the check: a lint, a scorecard rule with fixtures, a test. The finding then moves to
the first row of the table and cannot come back unseen. Triage outcomes are §5's.

## 7. Not done

| Option | Why not now |
|---|---|
| A CI gate on the issues | The issues are not in the diff, and a pull request's CI should not fail because someone filed an issue. `friction:audit` is run at triage |
| Scoring friction in Seikika for Seikika | The github connector does not read issues. A connector extractor would need the justification AGENTS.md asks for (*The box and the tools*) |
| Severity labels | The sighting count measures recurrence, which reporters can observe. Severity is a triager's judgement |
| An issue form for health findings | Reviews that find them are agents' runs, which call the script. People can open a `health` issue by hand and run `python3 scripts/friction.py audit --kind health --fix` |

## Sources

- Rust forge, *Issue triaging*: label prefixes `A-*`, `C-*`, `T-*` and others.
  <https://raw.githubusercontent.com/rust-lang/rust-forge/master/src/release/issue-triaging.md>
- Kubernetes test-infra, *label_sync/labels.md*: `kind/`, `area/`, `sig/`, `triage/duplicate`.
  <https://raw.githubusercontent.com/kubernetes/test-infra/master/label_sync/labels.md>
- Sentry docs, *Fingerprint rules*.
  <https://raw.githubusercontent.com/getsentry/sentry-docs/master/docs/concepts/data-management/event-grouping/fingerprint-rules.mdx>
- GitHub docs, *Syntax for issue forms* and *Closing an issue*, read from the docs' source
  repository because docs.github.com does not resolve in this environment.
  <https://raw.githubusercontent.com/github/docs/main/content/communities/using-templates-to-encourage-useful-issues-and-pull-requests/syntax-for-issue-forms.md>,
  <https://raw.githubusercontent.com/github/docs/main/content/issues/tracking-your-work-with-issues/administering-issues/closing-an-issue.md>
- The REST behaviour `scripts/friction.py` relies on was checked against this repository, not
  read from the REST reference: [the research log](../research-log/2026-12-06-friction-reports-labels-keys-and-the-first-reports.md).
