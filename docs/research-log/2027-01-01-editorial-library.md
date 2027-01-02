---
date: 2027-01-01
---

# Editorial library

The [editorial library in the writing guide](../../npm/site/src/content/docs/maintainers/writing.md#editorial-library) is the source for drafting and review. The [recipe](../../.seikika/writing-skill.json) copies the opening guidance into the skill and review checklist. Keep the full examples in the guide. Use this record when a new case calls for the reasoning behind a choice.

## Decisions from the first twenty comparisons

One editor compared drafts in conversation, often combining them. These are summaries of the choices, including the revisions to earlier rounds. Quoted fragments identify the wording under discussion. The examples illustrate prose decisions and do not establish product behavior.

### When a reader is getting started

- **1 and 12, choosing a story.** The editor joined the passing check and the contributor still unable to build with “but”. Later, both link examples lost on subject matter. Keep the connection between a passing check and a real consequence. Look for consequential cases beyond broken links. The migration example belongs with standard authors deciding what reversal means. A connector may inspect scripts. Saying Seikika inspects them misattributes that work.
- **2, a policy disagreement.** The editor preferred a story about agreeing to switch from npm to pnpm and then receiving a change that uses Bun. A list of policy questions hid the point at which reasonable people could disagree.
- **3 and 9, new vocabulary.** Count ten repositories and show what happens when one stops reporting. Save “denominator” for readers who need the calculation. Keep “Save the results of that first scan. This is your baseline.” Bold the first use. A textbook-style aside can help someone find a definition again without interrupting the story.
- **8 and 14, first steps.** “Open a recent pull request” sounded like creating one. The editor combined “Read the comments on a recently merged pull request” with a question about something the reviewer caught and the direct ending “You may have found an unwritten standard.” In the adoption example, point to a contributing guide, CI configuration and experienced reviewers.
- **19, an invitation.** Lead with a repository the reader knows. “You don't need to…” sounded like marketing as the first line of a guide. Reassurance can follow the invitation.

### When the reader has a decision to make

- **4, an incident.** The editor preferred checking for zero versus missing data. Humor felt inappropriate during an error investigation.
- **5 and 6, chronology.** “Yesterday” and “last month” implied unexplained dates. Use “stale” when the copies have already fallen behind. A change to the source followed by “before they go stale” got the sequence wrong.
- **7 and 10, purpose.** Replace “protect an outcome nobody needs” with “What would go wrong if your team stopped following it?” For review comments, ask how we can help the next person avoid the mistake in the first place.
- **11, a tie.** Both the general question about what two reviewers need to agree on and the example of an expired password reset link worked. This gives no reason to insist on a story every time.
- **13, cost.** A production incident explains the rollback requirement. “How much work would it take to find out?” gives a team a reason to consider automation.
- **15, sharing standards.** Name pytest and Cargo. After asking whether teams have to adopt the same runner, explain how common counts let them evaluate the same requirement.
- **16, missing context.** The editor needed the surrounding paragraphs to judge the transition. Use a directory reorganization to explain why test discovery might collect nothing. End with “Would you be comfortable shipping that release?” Avoid implying pytest exits successfully when it collects no tests.
- **17, a known quantity.** Keep the separate minimums of 500 and 80. Show the work of updating the first one after another 50 tests arrive. “Where did that number come from?” repeats a question the preceding text already settled.
- **18, tone.** The editor preferred “Of course, there's nothing inherently wrong with deleting a test” and retiring compatibility tests with an old Python version. It felt friendlier than asking whether the team should write 20 replacements.

### When explaining why Seikika exists

**20, homepage and philosophy.** The editor favored “Don't leave engineering standards to chance” and the memory of checking JavaScript syntax in review. Show how expectations change, then explain what Seikika does. The repeated review comment headline overlooked agents doing reviews. Connect the software inventory, ownership, standards and self-service actions. Include audits alongside review. Keep the cost of frequent verification for a later section and the evolution of language tooling for a longer essay. This direction applies to positioning. It does not prescribe a negative headline on every page.

## Trial on three other pages

Starting revision `c388ab54`. The author saw the decisions above. This is an application of the examples, with subsequent editorial feedback recorded below. The three passages exercise different tasks outside the comparison set.

- [Federation](../../npm/site/src/content/docs/concepts/federation.md) previously opened with several organizational levels and simulator links. Follow a build time from the CI team to the existing service catalog. Read through the rule and check what happens at exactly ten minutes and when the time is missing.
- [Restricted fields](../../npm/site/src/content/docs/operators/restricted-fields.md) previously started with the definition of a facet. Decide whether granting the on-call group access to one field would also expose it on other components. Check the extra scorecard grant before copying the YAML.
- [Portal recovery](../../npm/site/src/content/docs/operators/recover.md) previously assured readers that a database backup, manifest and secrets were sufficient before mentioning file storage. Identify what to save and how to avoid repeating an action whose record was lost.

For the next comparison, keep the heading and adjacent text visible. Record which sentences the editor would keep and whether the revision made the task easier. Check factual corrections separately. A preference for the more accurate passage alone tells us little about voice.

## Verification in the working tree

I built Seikika 0.20.0 and the maintainer and assessment connectors from this checkout on Linux. The preinstalled 0.1.1 binary lacked the skills command. Both generated files matched the recipe with `skills compile --check`, including the review rule with `--format review-rule`. With Vale 3.32.0 on PATH, `python3 scripts/check-writing.py` (the command behind the writing task) reported no alerts on the four public files.

For each of those files I ran `seikika skills check .seikika/writing-skill.json site-page:PATH` with its checkout path. Each passed all nine site rules and included the library under manual review. The writing rubric covers none of the four. Running `seikika assess check .seikika/writing/seikika.yaml` reported stale reviews for the Grafana example and the standards and compiled skills guides. The [review scope](../../.seikika/writing-scope.json) includes the writing guide in each subject. Leave the original verdicts with the inputs their assessors actually reviewed.

For the federation example, I took the portal header, inventory connector and Service kind from the [extension test](../../crates/seikika-derive/tests/extensions.rs). I kept the pipeline connector under the name `gitlab-ci`, omitted the design connector and used the guide's first YAML block unchanged. In a temporary portal, I supplied three service records with names matching the pipeline project IDs. Two pipeline records had `signed: true` and durations of 10 and 11 minutes. The third service had no pipeline record. With `seikika report /tmp/voice-ci --fixtures -o json`, the fast rule passed for 10 and failed for both 11 and the missing record. This exercises the rule locally, without a live GitLab integration.

For recovery I checked the [restore rehearsal](../../experiments/operations/rehearse.py) and [earlier backup trial](2026-12-26-backup-and-restore-lifecycle-benchmark.md). I did not run a live Postgres restore or create an external repository. The repository request illustrates a possible side effect. All three draft pages retain the original command and configuration blocks.

The five [named reader tests](../../crates/seikika-serve/tests/named_readers.rs) passed with OpenFGA required and available, using `cargo test --locked -p seikika-serve --test named_readers`. These tests cover the grant model with sample identities. They do not exercise a production payments component.

I ran the site's `pnpm run build:inputs` with the checkout CLI and standalone verifier, then checked the Next output from `SEIKIKA_DOCS_CHANNEL=next pnpm exec astro build --outDir .generated/voice` in `npm/site` (293 pages). Headless Chromium loaded the four edited pages from local files at 390 and 1280 CSS pixels. The new passages and headings appeared at both widths. No page overflowed horizontally and all fragment-only links in the main content had targets. This was a layout check without a screen reader. I did not build the Stable edition.

## Follow-up on the federation example

The editor preferred the concrete opening but asked why the teams would need separate portals. The build-time rule works in one portal. Keep it for field extensions. For the opening, use the [existing foundation scenario](../../examples/enterprise-federation/orgs/open-source-foundation.yaml). Independent projects share a maturity scorecard while retaining separate definitions of a release. The scenario checks that both records for the same tag survive in the parent view. When explaining a capability, look for a worked example in the repository that shows why someone would choose it over the simpler option.

The editor preferred a full-stack example to another cloud infrastructure story. The opening now uses [the checkout team and five departments](../../examples/enterprise-federation/orgs/functional.yaml). The security team looks across products while the checkout team looks across disciplines. The checkout portal includes packages directly. The parent portal combines the six views. Preserve that distinction when explaining why teams might choose federation.

The editor chose the checkout version over the foundation example. This preference applies to the federation introduction. It leaves room for infrastructure examples when they fit the task.

## Follow-up on restricted fields

The editor preferred the on-call example (A) with reservations and found the definition-first paragraph (B) too dense. The editor did not identify a specific fault in A. The revision separated the access decision from a table of default permissions. The editor called it “good enough.” Keep the revision and treat the table as an option for similar material.

## Follow-up on portal recovery

The editor chose B for [restoring a portal](../../npm/site/src/content/docs/operators/recover.md#restore-it). A ended with a general instruction to check the target before repeating an action. B kept that instruction and illustrated the risk with a repository request.

> Before you repeat an action, check its target. For example, if someone requested a new repository after the backup, check whether the repository exists. Restoring the portal can erase the record of the request even though the repository is still there.

The editor gave no reason for the choice. This preference applies to the passage as a whole.
