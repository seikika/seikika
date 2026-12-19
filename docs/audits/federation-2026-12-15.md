# Following a federation finding to its source

Design review for maintainers and report authors, 15 December 2026. The scope is the
native Seikika reader with the two [portfolio examples](../../packages/portfolio/README.md).
Compare the original reader at `138f7ef9` with the directory at `db363268` and the citation view
at `f3ae35f2`. The underlying observations stayed fixed. The Follow-up panel used
`76d1c22c`, Comparison used `c991ecd0` and Clarity used `16688d76`. References used `afb17eef`. Independent external observations imply no project endorsement.

## What changed for a newcomer

A visitor can start with OpenFGA and see why seven passing repository checks coexist
with a project-wide failure. They can open the four related repositories with missing
visible checks, inspect the reported input and decide whether to investigate a hidden
ruleset. The directory also exposes the population behind each language comparison.
The hardest remaining question is whether a visitor understands when the evidence
stops at a declaration.

The scope is the shared reader. The existing catalog, published rules, scores and
per-source fields drive every view. The reader leaves collection, policy and verification
to their existing owners. It has no CNCF or Apache lookup table.

**Bottom line.** The original panel could answer three of six questions from
the screens. Both panels on the shared section links could answer all six.
They still had to scroll back from a citation to reconcile the two verdicts.
The final change repeats that context beside the citation. A browser test now
checks what the recipient sees. The panel scores describe the screens they
reviewed. We have no measured human success rate or time saving.

## Reader decisions

The six tasks were fixed before inspecting the initial renders. The working standard is
the [design audit procedure](https://github.com/seikika/seikika/blob/ea86fc8e/plugins/seikika-operator/skills/design-audit/SKILL.md).
We want a reader to reach the right observation, explain its limits and recover the list.
All usability and delight dimensions are in scope. A superior visual treatment cannot
offset a lost task. The panel is a proxy. Real visitor benefit remains unmeasured.

| Reader | Task | What a correct answer depends on |
| --- | --- | --- |
| Newcomer | Estimate coverage and name a strength and a gap | Distinguish 269 projects, 712 repository publications and 247 language records. Report who observed them. |
| Dependency reviewer | Explain OpenFGA | The primary shows a required check. Four listed repositories lack a visible check. The member-wide requirement fails. |
| Go maintainer | Find test-command coverage and inspect a missing case | Of 183 Go records, 142 pass and 41 are skipped. Restore the selection after opening a record. |
| Standards owner | Trace a missing required check | Of 712 repositories, 405 fail this public visibility rule. Inspect effective rulesets before changing policy. |
| Operator | Share the youki observation | The Rust detector skipped testing. A separate local rule found the recipes. The agent's source review cannot establish successful execution. |
| Second portfolio newcomer | Compare Arrow Go with peers | The Apache sample has eight projects and nine language records. Use a check with the correct unit and inspect the publisher. |

## Which design won

We rendered three HTML studies over the dated observations at desktop and mobile widths.
The action queue led with 405 public failures and made a raw count look like a risk ranking.
The language matrix answered a precise question but assumed the visitor already had one.
The searchable index let a newcomer start with either a known name or an unfamiliar check.
We chose the index, kept the largest pass, fail and skip counts together, and moved the
matrix into each comparison. These were design judgments. No preference trial was run.

| Priority | Evidence in the original | Decision in the shared reader |
| --- | --- | --- |
| 1 | Repeated zeroes in the catalog and a one-source pass under whole-federation navigation gave contradictory impressions. | Separate record types from definitions. Retain each source and compare only identical published definitions. Display actual rule outcomes with a labeled denominator. |
| 2 | The claim about maintainers contradicted the disclaimer on repository pages. | Lead with the source title. The result page separates observation, applicability and remediation. |
| 3 | A project hid its primary in the field dump. A Rust source review appeared far from the local rule. | Link unambiguous exact names and other records in a publication. Show separate checks and cited support together. Name matches never enter scoring. |
| 4 | The repository and language pages scrolled 295 pixels sideways at 390 pixels. The expanded source list was 40,715 pixels high at desktop width. | Reflow facts, break identifiers, page the lists and give a source its own address. The same publication fits within 886 pixels of desktop height. |
| 5 | A saved scope hid the global population. Search state vanished after drilling down. | Give bare directory links a predictable scope. Put filters, group and page in the address. Show a return path and test browser history. |

We retained the complete operator report for custom workflows. We didn't invent an overall
grade, derive ownership from similar strings, infer missing relationships, or call an
unevaluated record a failure. The examples use the same presentation code. The reader
does not ship a list of projects, tools or programming languages.

## Validation and limits

The route sweep changed browser hashes and checked the rendered heading, publisher or
artifact identity, width and script errors. It covered 1,228 CNCF records, 713 publications
including the parent, 3,475 source scorecards and 3,475 rule routes, plus 166 Apache detail
routes. The sweep is automated. For visual judgment we sampled 26 states
at 390 and 1,366 pixels in light and dark mode. The earlier scorecard and full overview
captures inherited a single-source selection. We repeated both at full desktop scope before
using the baseline. The original full overview was 205,917 pixels tall at that width.

Run the [portfolio walkthrough](../../npm/report-ui/scripts/portfolio.mjs) against both
web exports as described in the package guide. It uses local artifacts and no remote
services. It tests keyboard clearing, a search miss, real links, filtering, paging, browser
Back, reload, publication identity and share links at 320, 390 and 1,366 pixels. Additional
[unit tests](../../npm/report-ui/scripts/federation.test.mjs) use factory batches and shifts
to check missing groups, changed definitions, denominator separation and unavailable sources.

| Desktop surface | Elements before and after | Page height in CSS pixels before and after | Horizontal overflow at 390 pixels before and after |
| --- | --- | --- | --- |
| Overview | 5,350 to 374 | 1,627 to 2,388 | 0 to 0 |
| Catalog | 11,243 to 287 | 51,711 to 1,885 | 0 to 0 |
| OpenFGA project | 4,486 to 395 | 2,737 to 3,231 | 0 to 0 |
| OpenFGA repository | 4,712 to 302 | 4,064 to 2,498 | 295 to 0 |
| Go record | 4,493 to 241 | 3,581 to 2,780 | 295 to 0 |
| Test command comparison | 6,361 to 1,366 | 3,815 to 3,618 | 0 to 0 |
| Selected source | 5,430 to 85 | 40,715 to 886 | 8 to 0 |

On the final overview the estimated first-screen word count fell from 418 to 160. Across the DOM,
monospace text fell from 42% to less than 1%, font sizes changed from eight to eleven
and hue bins from four to five. The capture script also counts some collapsed text.
These are diagnostic changes. They don't establish a faster decision. The project page
is taller because it now gives readers a way to investigate member results.

## Independent panel results

Independent agent panels saw the tasks, the rubric and rendered evidence only. Scores are individual
judgments on a scale from zero to four. A median of three means the reviewer expects
success with some friction. The per-dimension median is the measure. Do not add the
columns to hide a weak dimension. The second capture set also shows intermediate
filtered task states. This helped reviewers spot ambiguity that the original set could
not expose, so the comparison is descriptive.

### Usability

| Build and reviewer | Answer | Language | Recognition | Hierarchy | Integrity | Consistency | Control | Honesty | Access | Density |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Original · Iris | 2 | 2 | 2 | 2 | 2 | 1 | 2 | 2 | 2 | 1 |
| Original · Oak | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 1 |
| Original · Dune | 2 | 2 | 2 | 2 | 1 | 2 | 2 | 2 | 2 | 1 |
| Original median | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 1 |
| Directory · Sand | 3 | 3 | 2 | 3 | 3 | 3 | 3 | 3 | 3 | 3 |
| Directory · Lake | 3 | 2 | 2 | 3 | 3 | 3 | 3 | 3 | 3 | 3 |
| Directory · Pine | 3 | 3 | 2 | 3 | 3 | 3 | 3 | 3 | 3 | 3 |
| Directory median | 3 | 3 | 2 | 3 | 3 | 3 | 3 | 3 | 3 | 3 |
| Follow-up · Elm | 3 | 2 | 3 | 3 | 3 | 3 | 3 | 4 | 3 | 3 |
| Follow-up · Birch | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 3 | 3 | 3 |
| Follow-up · Wren | 3 | 3 | 3 | 3 | 3 | 3 | 3 | 4 | 3 | 3 |
| Follow-up median | 3 | 3 | 3 | 3 | 3 | 3 | 3 | 4 | 3 | 3 |
| Comparison · Rose | 3 | 3 | 3 | 3 | 3 | 3 | 3 | 3 | 3 | 3 |
| Comparison · Cedar | 3 | 3 | 3 | 3 | 4 | 3 | 4 | 4 | 3 | 3 |
| Comparison · Reed | 3 | 3 | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 3 |
| Comparison median | 3 | 3 | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 3 |
| Clarity · Mist | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 4 | 3 | 3 |
| Clarity · Snow | 3 | 3 | 4 | 3 | 4 | 3 | 4 | 4 | 3 | 3 |
| Clarity · Cloud | 3 | 3 | 3 | 3 | 4 | 3 | 4 | 4 | 3 | 3 |
| Clarity median | 3 | 3 | 3 | 3 | 4 | 3 | 4 | 4 | 3 | 3 |
| References · Amber | 3 | 3 | 3 | 3 | 3 | 3 | 4 | 4 | 3 | 3 |
| References · Sage | 3 | 3 | 3 | 3 | 3 | 3 | 4 | 4 | 3 | 3 |
| References · Quartz | 3 | 3 | 3 | 3 | 3 | 3 | 4 | 4 | 3 | 3 |
| References median | 3 | 3 | 3 | 3 | 3 | 3 | 4 | 4 | 3 | 3 |
| Reader · Ash | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 4 | 3 | 3 |
| Reader · Hazel | 3 | 3 | 3 | 3 | 4 | 3 | 4 | 4 | 3 | 3 |
| Reader · Fir | 3 | 3 | 3 | 3 | 4 | 3 | 4 | 4 | 3 | 3 |
| Reader median | 3 | 3 | 3 | 3 | 4 | 3 | 4 | 4 | 3 | 3 |
| Repeat · Pearl | 3 | 3 | 3 | 3 | 4 | 3 | 4 | 4 | 3 | 3 |
| Repeat · Flint | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 4 | 3 | 3 |
| Repeat · Slate | 3 | 3 | 3 | 3 | 4 | 3 | 4 | 4 | 4 | 3 |
| Repeat median | 3 | 3 | 3 | 3 | 4 | 3 | 4 | 4 | 3 | 3 |
| Package · Maple | 3 | 3 | 3 | 3 | 4 | 3 | 4 | 4 | 3 | 3 |
| Package · Ocean | 3 | 3 | 3 | 3 | 4 | 3 | 4 | 4 | 3 | 3 |
| Package · Dawn | 3 | 3 | 3 | 3 | 4 | 3 | 4 | 4 | 3 | 3 |
| Package median | 3 | 3 | 3 | 3 | 4 | 3 | 4 | 4 | 3 | 3 |
| Replication · Fern | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 3 | 3 | 3 |
| Replication · Willow | 3 | 3 | 3 | 3 | 4 | 3 | 4 | 4 | 3 | 3 |
| Replication · Brook | 3 | 3 | 3 | 3 | 4 | 3 | 4 | 4 | 3 | 3 |
| Replication median | 3 | 3 | 3 | 3 | 4 | 3 | 4 | 4 | 3 | 3 |
| History · Oakleaf | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 4 | 3 | 3 |
| History · Clay | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 4 | 3 | 3 |
| History · Drift | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 4 | 4 | 3 |
| History median | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 4 | 3 | 3 |
| Check · Hill | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 4 | 3 | 3 |
| Check · Spring | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 4 | 3 | 3 |
| Check · Bay | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 4 | 3 | 3 |
| Check median | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 4 | 3 | 3 |
| Share · Deltafir | 3 | 3 | 3 | 3 | 4 | 4 | 4 | 4 | 4 | 3 |
| Share · Garnet | 4 | 3 | 4 | 3 | 4 | 3 | 3 | 4 | 4 | 3 |
| Share · Kelp | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 4 | 3 | 3 |
| Share median | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 4 | 4 | 3 |
| Delivery · Marigold | 3 | 3 | 4 | 3 | 4 | 3 | 3 | 4 | 4 | 3 |
| Delivery · Fjord | 4 | 3 | 3 | 3 | 4 | 3 | 3 | 4 | 4 | 3 |
| Delivery · Opaline | 4 | 3 | 3 | 3 | 4 | 3 | 3 | 4 | 4 | 3 |
| Delivery median | 4 | 3 | 3 | 3 | 4 | 3 | 3 | 4 | 4 | 3 |

### Delight

| Build and reviewer | First impression | Interaction | Progress | Voice |
| --- | --- | --- | --- | --- |
| Original · Iris | 2 | 2 | 3 | 2 |
| Original · Oak | 2 | 2 | 3 | 2 |
| Original · Dune | 2 | 2 | 3 | 2 |
| Original median | 2 | 2 | 3 | 2 |
| Directory · Sand | 3 | 3 | 2 | 3 |
| Directory · Lake | 3 | 2 | 2 | 3 |
| Directory · Pine | 3 | 3 | 2 | 3 |
| Directory median | 3 | 3 | 2 | 3 |
| Follow-up · Elm | 3 | 3 | 2 | 3 |
| Follow-up · Birch | 3 | 3 | 3 | 3 |
| Follow-up · Wren | 3 | 3 | 3 | 3 |
| Follow-up median | 3 | 3 | 3 | 3 |
| Comparison · Rose | 4 | 3 | 3 | 3 |
| Comparison · Cedar | 4 | 3 | 3 | 3 |
| Comparison · Reed | 3 | 3 | 3 | 3 |
| Comparison median | 4 | 3 | 3 | 3 |
| Clarity · Mist | 3 | 3 | 3 | 3 |
| Clarity · Snow | 3 | 3 | 3 | 3 |
| Clarity · Cloud | 4 | 3 | 3 | 3 |
| Clarity median | 3 | 3 | 3 | 3 |
| References · Amber | 3 | 3 | 3 | 3 |
| References · Sage | 3 | 3 | 3 | 3 |
| References · Quartz | 4 | 3 | 3 | 3 |
| References median | 3 | 3 | 3 | 3 |
| Reader · Ash | 3 | 3 | 3 | 3 |
| Reader · Hazel | 3 | 3 | 3 | 3 |
| Reader · Fir | 3 | 3 | 3 | 3 |
| Reader median | 3 | 3 | 3 | 3 |
| Repeat · Pearl | 3 | 3 | 3 | 3 |
| Repeat · Flint | 3 | 3 | 3 | 3 |
| Repeat · Slate | 3 | 3 | 3 | 3 |
| Repeat median | 3 | 3 | 3 | 3 |
| Package · Maple | 3 | 3 | 3 | 3 |
| Package · Ocean | 3 | 3 | 3 | 3 |
| Package · Dawn | 3 | 3 | 3 | 3 |
| Package median | 3 | 3 | 3 | 3 |
| Replication · Fern | 3 | 3 | 3 | 3 |
| Replication · Willow | 3 | 3 | 3 | 3 |
| Replication · Brook | 3 | 3 | 3 | 3 |
| Replication median | 3 | 3 | 3 | 3 |
| History · Oakleaf | 3 | 3 | 3 | 3 |
| History · Clay | 3 | 3 | 3 | 3 |
| History · Drift | 3 | 3 | 3 | 3 |
| History median | 3 | 3 | 3 | 3 |
| Check · Hill | 3 | 3 | 3 | 3 |
| Check · Spring | 3 | 3 | 3 | 3 |
| Check · Bay | 3 | 3 | 3 | 3 |
| Check median | 3 | 3 | 3 | 3 |
| Share · Deltafir | 3 | 4 | 3 | 3 |
| Share · Garnet | 4 | 3 | 3 | 3 |
| Share · Kelp | 3 | 3 | 3 | 3 |
| Share median | 3 | 3 | 3 | 3 |
| Delivery · Marigold | 3 | 3 | 3 | 3 |
| Delivery · Fjord | 3 | 3 | 3 | 3 |
| Delivery · Opaline | 4 | 3 | 3 | 3 |
| Delivery median | 3 | 3 | 3 | 3 |

### Task outcomes

Each entry counts reviewers predicting success out of three. The remainder rated
the task partial. A reviewer who could inspect the filtered list could still be unable
to verify a browser round trip from screenshots. The interaction checks cover that
separate question. Within Directory, Sand alone predicted Go success and Lake alone
rated Apache partial. All other cells with zero or three reflect unanimous judgments.

| Build | Orientation | OpenFGA | Go | Check visibility | youki | Apache |
| --- | --- | --- | --- | --- | --- | --- |
| Original | 0 | 3 | 0 | 3 | 0 | 3 |
| Directory | 0 | 3 | 1 | 3 | 0 | 2 |
| Follow-up | 3 | 3 | 0 | 3 | 0 | 3 |
| Comparison | 3 | 3 | 3 | 3 | 3 | 3 |
| Clarity | 3 | 3 | 3 | 3 | 3 | 3 |
| References | 3 | 3 | 3 | 3 | 3 | 3 |
| Reader | 3 | 3 | 3 | 3 | 3 | 3 |
| Repeat | 3 | 3 | 3 | 3 | 3 | 3 |
| Package | 3 | 3 | 3 | 3 | 3 | 3 |
| Replication | 3 | 3 | 3 | 3 | 3 | 3 |
| History | 3 | 3 | 3 | 3 | 3 | 3 |
| Check | 3 | 3 | 3 | 3 | 3 | 3 |
| Share | 3 | 3 | 3 | 3 | 3 | 3 |
| Delivery | 3 | 3 | 3 | 3 | 3 | 3 |

The first directory revision failed the design gate. Readers could find the numbers, but the
results list switched denominators. A repository label implied authorship. A Makefile
citation appeared to support branch settings. Apache peers were grouped by analysis
file. Recognition did not improve, and progress regressed. The original medals
suggested achievement, even where the scope was unclear.

### Follow-up decisions

- Keep the selected group denominator next to results. Label an all-skipped group as
  having no verdicts. Prefer complete repeated dimensions over sparse filenames.
- Identify source reports without attributing authorship. The snapshot supplies no
  verified observer identity. Keep this limit visible.
- For simple comparisons, expose the reported field and value. Keep rule-specific
  evidence separate from other links. Never evaluate policy expressions in the UI.
- Recognize when every published check on a record passes. Distinguish dated observations
  visually and preserve the revisions. Without comparable definitions and populations
  over time, avoid a progress claim.
- Put page controls at both ends of long results. Distinguish their navigation
  landmarks. Increase undersized targets and show the original record during comparison.

## Retest the follow-up

From the repository root, [build the examples](../../packages/portfolio/README.md#rebuild-either-example)
into `/tmp/guides`. If the installed CLI embeds an older reader, use the following
with the workspace dependencies installed. The local copy preserves the report data and
replaces only the presentation. Use a fresh directory for each run.

```sh
pnpm --filter @seikika/astro-report build
export REVIEW="$(mktemp -d)"
node --input-type=module <<'JS'
import { standalone } from "./npm/site/src/lib/report-edition.mjs"
import { mkdirSync, readFileSync, writeFileSync } from "node:fs"
for (const folder of ["", "apache/"]) {
  const target = process.env.REVIEW + "/" + folder
  mkdirSync(target, { recursive:true })
  const report = readFileSync("/tmp/guides/" + folder + "report.json", "utf8")
  writeFileSync(target + "report.json", report)
  writeFileSync(target + "index.html", standalone(JSON.parse(report)))
}
JS
CAPTURE="$REVIEW/captures" node npm/report-ui/scripts/portfolio.mjs "$REVIEW" "$REVIEW/apache" --inventory
```

When both web exports already have this reader, use them directly.

```sh
CAPTURE=/tmp/portfolio-captures node npm/report-ui/scripts/portfolio.mjs /tmp/guides /tmp/guides/apache --inventory
```

The two web exports must include both the UI and report data. The walkthrough expects
the example projects and dates. Use new expectations for a different population. None
of those identities ship in the shared components. The directory opens automatically
for compatible read-only reports when at least five publications repeat a definition.
Hosts with custom actions, aliases across observations, bespoke templates or other
workflows keep their existing navigation. The shared check view is available separately.

The follow-up passed all 836 Storybook probes. Across 104 full-document checks at 390
and 1,366 pixels, axe reported no violations. The narrow size scan found
no page overflow or small native controls. A broader scan caught four focusable tooltip
triggers below 24 pixels in each explorer view. The first revision had undersized
controls in 42 states. We also exercised
keyboard-only search, clearing, jumping to results, browser Back, saved views and opening
the page-two link in a new tab at 360 and 1,024 pixels with forced colors at 360.
These are Chromium checks. They do not establish WCAG conformance across browsers,
screen readers or touch devices.

The project page grew to 3,141 pixels, the test-command comparison to 3,605 pixels
and the source view stayed at 876 pixels at the desktop width. We chose to retain the
source limits, field names and extra page controls. The largest remaining uncertainty
is whether newcomers can explain a result independently after one visit.

## What the third panel still got stuck on

The follow-up reached the numerical floor. It failed the design gate. All three reviewers
identified a plausible wrong answer for the Go task. One also reported a major ambiguity
in the relationship between a link and the verdict it supposedly supported. The review
found defects missed by thousands of successful link checks.

| Severity | Reader risk | Decision in the shared reader |
| --- | --- | --- |
| 3 | A maintainer can mistake 122 of 267 repositories for 142 of 183 Go language records. | Put the unit before the check, keep units together and link directly to small groups. Name the record type on comparison links. |
| 3 | A source tree and a repeated outcome look like primary proof. A general citation can appear to support the wrong rule. | Label the reported field, link text, omitted detail and raw evidence separately. Preserve the original evidence. Put the other record’s references beside its local finding with an explicit scope limit. Only the producer can attach stronger evidence. |
| 2 | The observer caveat sat below the fold and ties looked definitive. | Put the limit above the title. State how many checks tied on the count. Distinguish artifact hashes from source commits. |
| 2 | A project hid related records with failures among many results. | Surface the linked publication's other record types and sort exact title matches with failures first. Show the affected count. Never use matches as inputs to the verdict. |
| 2 | Sharing moved the reader to the end of a long page. | Open a sheet over the current place. Let readers copy the address or use the selected text when clipboard access fails. Retain saved views. |
| 2 | The advanced grid clipped a column and its four keyboard targets were small. The reset link appeared joined to its count at 320 pixels. | Offer mobile column guidance, preserve horizontal table scrolling and column controls, increase target sizes and separate the count from the action. |
| 1 | Published values such as go and js use codes. | Retain the producer's exact values. A display vocabulary belongs with the producer. |

We kept direct group links and recognition for completed checks. We declined inferred
progress, strongest-project claims and celebratory rankings. The report has no basis
for comparing control effectiveness or the cost of fixing one finding against another.

## Verification at `c991ecd0`

The expanded walkthrough reopened a shared record in a second tab and tested a missing
clipboard API at 320 pixels. The emergency path selected the correct address. Keyboard
navigation at 360 and 1,024 pixels recovered the saved second page of Go results. Offline
touch emulation at 412 pixels reopened both reports with 200% text and no horizontal page
overflow on the OpenFGA project and Arrow Go language record. Managed Chromium disallowed
direct file URLs. We supplied local bytes through intercepted requests with network access
disabled. These checks do not exercise the private hosting layer.

All 90 reader tests and all 836 story views passed. The 9,057 detail routes passed at all
three widths. The 104 representative checks had no reported axe violations, script errors,
page overflow or undersized targets in the measured set including tooltip triggers. The
overview now has 366 elements and a first-screen word estimate of 160, with 11 font sizes,
five hue bins and under 1% monospace text. It grew from 1,805 to 2,392 desktop pixels since
the first directory revision. We accepted the extra space for direct group navigation. The
OpenFGA project is 3,252 pixels tall and the selected publication still fits in 876.

These checks cover the shared report templates and sampled workflows. They exclude the
original research field guide, every permutation of saved state and all combinations of
advanced grid settings. The advanced table intentionally scrolls within its own boundary.

### One regression remained

The fourth panel (Comparison) predicted success on all six tasks and raised no major
findings. New captures included an expanded skip, the recovered selection, the sharing
confirmation and the return to the full population. Part of the improvement in task
ratings may reflect those better captures. Honesty fell from four to three. All three
reviewers noticed that the same screen could show an input of “unknown” and zero
Unknown verdicts. Retain the input and explicitly explain which count it enters.

The next revision also responded to severity-two findings. Keep the same chart width
when a group is selected. Put long rosters in the original evidence disclosure and
offer a keyboard jump to related records with failures. Repeat the remediation inside
the expanded finding, label the destinations and enlarge the share sheet close control.

## Shortening the route to evidence

The Clarity panel reviewed `16688d76`. All six tasks were answerable. All reviewers
rated integrity and honest states at four. The first-impression median fell from four
to three. The reviewers cited the repeated rows and the phone view pushing the largest
skip count offscreen. One reviewer raised a major obstacle to the youki task. At 320
pixels the agent review appeared about 2,200 pixels down the page.

At `afb17eef` the record offers separate jumps for references and other checks. The
browser test focuses the heading by keyboard and requires the cited Just recipe to
be within the viewport after one activation. The test uses a known example. The UI
discovers field names from the publication. It does not interpret arbitrary prose to
attach a review to a verdict.

On phones the counts stay together. Long definitions remain available on their
catalog destinations. In a failure selection each group now labels its pass fraction
directly. Counts in the catalog use consistent thousands separators. These are shared
reader changes. The evidence, published definitions and evaluator remain unchanged.


## Reference navigation checks

For `afb17eef` all 90 reader tests, all 836 Storybook views and the complete route
sweep passed again. All 104 representative scans passed the same axe, size, script and
page-width checks. The workflow tests reached both youki destinations. The cited lines
were visible immediately after activating Record references at all three widths.
The new evidence includes an extra capture at that point. Repeat the checks after
changing the data, typography or the navigation. Screen-reader behavior, physical
devices and unassisted human comprehension remain untested.

The References panel found all six tasks answerable and no major issues. Integrity
fell from four to three. We traced this to two views. The 1/1 and 8/8 highlights
used dozens of decorative segments. Adjacent records could have equally full bars
with different numbers of checks. Neither rendering changed the underlying totals.
At `c566f13e` the highlight is continuous and the catalog states each record's own
denominator. On mobile, the overview also offers the full unit definitions in a
disclosure. The reader no longer leads with a related result when there is only a
single title match. That match still appears under related records.

## Reader verification

The Reader and Repeat panels used the same rendered evidence from `c566f13e`. The second panel
is an independent replication on a frozen build. No changes were made between them.
All 90 reader tests, 836 story views, 27,171 route checks, the 104 representative scans
and keyboard and disconnected touch tests passed. Counts include both portfolios.
The design decisions above belong to the reader. The frozen examples remain independent
observations with the same evidence limits.

The Reader and Repeat panels each predicted success for all six tasks. Both reached
the numerical floor. Both failed the comparative gate. Ash and Flint independently
flagged the effort of reconciling a skipped Rust test, an external declaration and a
review as major. Fir found that readers could still choose a repository check when
they wanted language coverage. The jumps fixed navigation. They did not explain
what an unstructured list of support statements meant.

## A package change with the reader held fixed

At `7d5724e5` the two 0.2.1 packages name the unit in the test titles. The portfolio
producer groups each review with its citation and missing evidence. When a declaration
has been reviewed and no command path is known, it explains that the review leaves
the automated result unchanged. No project names, language relationships or parsing
of review prose were added to the reader. See the [producer](../../packages/portfolio/support.py)
and [profile tests](../../packages/portfolio/test_portal.py).

We reran the [builder](../../packages/portfolio/assemble.py) and both profiles passed
22 tests each. We compared the original exports and the new exports before changing the
review site. For each report keyed by child identity (and separately for each parent),
compare the complete scores, entity identities and field values except the display list
`support`. Compare every check definition, allowing only a title change on `go-tests`
and `language-testing`. Compare the sorted review links, the clause files byte for
byte, and the complete evidence export after omitting only `projects[].guide.support`.

| Portfolio | Reports with parent | Records | Scores unchanged | Review links preserved | Child digests changed |
| --- | --- | --- | --- | --- | --- |
| CNCF | 713 | 1,228 | 3,971 | 5 | 267 |
| Apache | 9 | 25 | 82 | 0 | 8 |

All other compared fields matched, including raw reviews and history. The byte changes
matter to operators. A display change can require a new approval for a pinned report.
Do not update approved digests automatically. Operators should also avoid mixing these
editions when comparing groups. Exact matching deliberately keeps different published
titles apart.


## Package verification

The Package and Replication panels used the same revised examples. The reader build
was unchanged from the 836-view Storybook run. The walkthrough on the regenerated
examples again passed 27,171 route checks, 104 rendered scans and the keyboard and
disconnected touch checks. Both accuracy replays matched the checked-in results.
The ZIP checksums were verified before publication to the private review site.

This remains an agent walkthrough. The next evidence should come from newcomers
considering a real dependency. Ask what they would investigate about OpenFGA before
adopting it and let them choose their path. Observe which denominator they cite, whether
they open the supporting record and what they think the observation proves. Repeat with
a maintainer on an unfamiliar project. A project may have effective protections that a
public observation cannot see.


### What remains

The two package panels agreed on all fourteen medians. The first raised no major
issues. The second did. Fern saw “tests pass” in OpenFGA history where the producer
had measured discovery of a command. This is a severity-three honesty issue, even
though the cited support field said execution was unknown. At `c4e578f8` each
historical entry now names the discovered command and states “Execution unverified”.
The [producer test](../../packages/portfolio/test_portal.py) checks the exact sentence.

The remaining severity-two issues are extra scrolling to outcomes on unfiltered
comparisons, the separation between a cited review and the result on small screens,
and technical applicability expressions. The review and the local check have different
subjects and evidence. Preserve that separation until the producer can link a review
to a specific claim. A rule author can supply a more useful explanation than an
automatic rewrite of an arbitrary expression. Severity-one polish includes displaying
source codes like js alongside human names and the Share link wrapping at 320 pixels.
The latter keeps the target usable.

For the corrected package both profiles passed 23 tests each. Compare all historical
entries in order, replacing only the old phrases for the test and analysis results with
their discovery wording and the explicit execution caveat. All 722 CNCF and 27 Apache
entries preserved their date, revision and two discovery outcomes. The score comparison
above still held, covering all 4,053 score objects. The original data and raw review
citations remain unchanged.

## Sharing a reviewed record

History and Check used the same captures from `c4e578f8`. The history wording
held up. Both panels gave control and navigation a three, down from four. Reviewers
found that copying the record link would leave the recipient at the top of the page.
Three reviewers (Clay, Spring and Bay) flagged the gap between results and citations
as severity three. In the 320-pixel view, the first skip was about 800 pixels down,
the separate pass about 1,700 and the explanation over 2,200. Both panels missed
the design gate even though every reviewer could answer all six questions.

In `0aa624a6`, the shared reader puts a single separate result beside the summary
when an unevaluated check is present. A skipped check can link directly to the
record’s references. The reader never assigns an arbitrary record citation to a
particular check. That stronger claim would require a relationship from the publisher.

Both destinations have addresses. The walkthrough activates them from the keyboard,
copies the references link and opens it in a new tab. At each of the three widths the
receiving browser focused the section and displayed the cited Just recipe lines 45–53
without scrolling. The link targets the section in this snapshot. Reordering citations
or replacing a publication can change what readers see there.

The audit covers the directory and the routes reached from it. We did not enumerate
every setting or filter combination. A keyboard walkthrough and an automated scan
cannot establish accessibility for every assistive technology.

### Field guide handoff

A separate check covered the earlier, independently authored field guide on the
private review site. We inspected the directory, project, language, history,
comparison and standards screens at phone and desktop sizes. We walked
293 CNCF and 32 Apache routes at all three widths, checking for script errors,
missing headings, wrong project titles and horizontal overflow. These counts
include the 269 and eight projects and the named guide and standard routes.
They exclude arbitrary pairs and filter combinations.

The guide offered two links to the report and both forgot the current project.
The private site now has one link that targets the corresponding project on
detail pages. We matched each project key and title against the exported records,
checked the link targets on all three widths and followed the OpenFGA and
Arrow Go handoffs. The guide still contains long project pages and uses different
sampling rules. Presenting a count of Go tool mentions as equivalent to test
command discovery would mislead readers.

This handoff change belongs to the private site's navigation. It is separate
from the software distributed by Seikika. Browser tests replayed the static files
with network requests intercepted. They did not test the hosting service's login.

### Checks on the shared links build

The build at `0aa624a6` passed all 90 reader tests, type checking, lint,
836 Storybook views and 27,171 detail route checks. A fresh 104-view sample
recorded zero page errors, axe findings, undersized targets in the capture probe
or horizontal overflow. The keyboard walkthrough covered 360 and 1,024 pixels.
Both reports reopened with the same fragment offline. The sampled pages also
fit at 200% text size. This is Chromium evidence. It does not cover physical
phones or another browser engine.

### What a recipient sees

Share and Delivery saw the same evidence from `0aa624a6`, including the first
screen of a new tab. All six reviewers could answer all six questions. Share
reported no major findings. Delivery raised the answer-first median, but Opaline
rated the missing verdict context on a shared citation as severity three.
Other reviewers found the same problem less disruptive. The task requires a
reader to explain the automated verdict, the local result and the review. Directly
landing on the review hid the first two. We treated this as a real regression.

At `f3ae35f2` the references section repeats the outcome distribution for the
record, links its publication and identifies the separate result when there is one.
The same generic distribution component appears on both sides of the jump.
The recipient test requires all three pieces of context and verifies the position
of the cited lines in the viewport. We kept the reviews separate from individual
rule evidence because the publisher has not asserted that relationship.

Remaining issues include the distance to the selected peer group on narrow
screens, limited explanation of why the Apache projects were selected, technical
expressions and lowercase language keys. Possible refinements, in order of reach,
are a more compact selected-group summary, a preview of the destination title
in the sharing dialog and a summary of unchanged history for comparable observations.
These would add text to dense pages. Check the next newcomer sessions before
adding them. All results here concern findability and presentation. The accuracy
study still misses the [scanner's recall target](../../experiments/portfolio-proof/README.md).
