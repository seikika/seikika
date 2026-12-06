# Can a team carry a writing standard through two releases?

This benchmark follows a maintainer from a disputed editorial decision to two installable releases and an independently checked migration. The endpoint is whether fresh consumers can use what shipped to make the right decisions, explain a change, and refresh the right evidence. A shell script, a Markdown checklist and a Seikika package are all eligible.

The incident is real. In Seikika’s writing experiment, six reviews challenged a healthy scorecard example because its help excerpt showed a neighboring flag. Correcting the evidence resolved the disagreement. The release dates, product policy and consumer pages in this exercise are constructed. The benchmark measures one slice of editorial quality: evidence for command-line options. [Incident and diagnostic replay](../writing-assessments/DETECTION.md) · [Benchmark design standard](../../docs/design/benchmark-authoring.md)

## Frozen comparison

Use three matched pairs of fresh maintainers at minimum. Randomize the order and assignment within each pair. Give each arm the same pinned source material, normal Git, scripting and CI tools, model, harness, budget, user requirements, checkpoints and evaluator. The native arm builds with Markdown, scripts and ordinary CI; the Seikika arm additionally gets the released Seikika tools and may use them wherever beneficial. Neither arm receives a finished rule, reference implementation or previous writing scorecard. Count setup, authoring, tests, packaging, interpretation and maintenance effort in both. The unit is one maintainer's two releases plus two fresh consumers. Consumers get only those release bundles and the unlabeled inputs. They work independently, use the same harness, and can invoke any documented local command.

Register the private independently labeled bank, allocation commitment, exact commit, harness/model, image, role budgets and session settings before dispatch. Use the same secret bank in every arm. The included bank and synthetic raters are **open calibration**. New trial authors and consumers must have no access to the evaluator checkout, private labels, peer work or future phase. Stage each packet on a separate workspace; the coordinator commands alone do not provide an OS sandbox. Supply both consumers the prerequisites declared by their release, including the common pinned Seikika install if requested. Record installation and dependency friction.

Use at most 25 minutes for each author release and 15 minutes for each consumer phase, the same tools and token limits within each role, and the first handoff or timeout as the stopping rule. Allow local commands and files only. Record wall seconds per stage, model tokens and tool calls from the harness, with unavailable telemetry recorded as missing. Include timed-out and incomplete slots in the denominator. Report stage times, tool calls and tokens for both successful and unsuccessful slots; the time between dispatch and collection includes scheduling. Use no self-reported efficiency estimates.

## Outcomes and decision rule

For each release, both consumers return a decision per page. During migration each consumer answers three separate questions: did the *published decision* change, did the new *policy alone* change the old decision on the old packet, and must the original help evidence be collected again? A new policy requires a new judgment on every page; an unchanged source packet can be reused. A changed packet needs fresh source evidence even when its verdict stays the same. Preserve false approvals, false rejections, abstentions (including correct review referrals), missing decisions, agreement and cost by phase. Two readers agreeing on the wrong decision earns no correctness credit.

A team succeeds only when both readers get every decision and migration answer right, both releases have an independently accepted handoff review, and the required work was handed off within budget. A missing handoff is a failed slot. Record release design, conformance examples, reasons behind intentional changes, reproducibility, consumer feedback and limitations in the blinded review. Replay a claimed command on a fresh checkout. Use the precise instructions in REVIEW.md. The two releases use a single development lineage: the first is sealed before the author receives the second incident; consumer v1 answers are sealed before they receive v2.

Primary comparative bar: at least two of three successful Seikika teams and at least two more successes than native. A tie or a smaller difference misses the bar. Publish per-pair outcomes and per-stage effort regardless. Report effects descriptively for these sessions. With three pairs, equal success and lower observed effort is a lead to investigate, never a supported speed claim. A win cannot establish general writing quality, production adoption or economic value.

## Run

Use Python 3.12+ at this directory. The open calibration needs only the standard library.

```sh
python3 calibrate.py --check
python3 lifecycle.py --help
```

For each scored slot use a new private state directory. The coordinator initializes it with an independent bank in the same format as cases.json. The state records its SHA-256. Keep this directory off all participant machines. Copy only the named outgoing packets to each role and copy its return files to an intake directory. Use `start` immediately before dispatch and `finish` at the first handoff. See the commands below, replacing STATE, BANK, ROLE and RETURN with actual paths or names.

```sh
python3 lifecycle.py init STATE BANK --arm native
python3 lifecycle.py start STATE author1
python3 lifecycle.py checkpoint STATE author1 design DESIGN-NOTE
python3 lifecycle.py checkpoint STATE author1 kit KIT-FILE
python3 lifecycle.py finish STATE author1 RETURN
# Start reader1a and reader1b on separate machines. Finish both before author2.
python3 lifecycle.py start STATE reader1a
python3 lifecycle.py finish STATE reader1a RETURN
python3 lifecycle.py start STATE reader1b
python3 lifecycle.py finish STATE reader1b RETURN
python3 lifecycle.py start STATE author2
python3 lifecycle.py checkpoint STATE author2 impact IMPACT-NOTE
python3 lifecycle.py checkpoint STATE author2 kit KIT-FILE
python3 lifecycle.py finish STATE author2 RETURN
# Repeat start and finish for reader2a and reader2b, preserving each reader’s identity.
python3 lifecycle.py grade STATE --review REVIEW.json
```

For a scored comparison, run `python3 compare.py register BANK SETTINGS.json REGISTRATION` first. SETTINGS.json must pin revision, image, model, harness, tokenBudget, tools and reviewer. Record the printed commitment outside the coordinator directory before dispatch. Use the six opaque IDs and dispatch order in the private allocation. Pass the corresponding --slot ID at init, or name each state directory with its ID. Save each grade under REPORTS/ID.json. After independent reviews are sealed run `python3 compare.py score REGISTRATION/allocation.json COMMITMENT REPORTS`. It checks report identity and bank, counts missing reports as failures and prints all three pairs.

Use --arm seikika for the other arm. Collect the first design or impact note immediately before implementation, then the working kit before packaging. Checkpoints bind the submitted bytes and record elapsed time since the last milestone. Time remaining until release handoff measures packaging and release. Each finish accepts --tokens and --calls. Share the checkpoint instructions with both authors.

Readers can report fixed categories of friction. The second author sees aggregated friction categories and decision counts; free text remains with the independent reviewer to protect the private cases.

A start prints the outgoing directory. Authors return a release directory; readers return a directory containing answers.json. A timeout or missing handoff is recorded with `finish STATE ROLE --missing`. A missing author release stops further useful work; grade the slot as incomplete. Run grade before accepting a blinded review to inspect deterministic outcomes. `--review` binds the independent review to the sealed releases. The comparison script consumes three paired reports as described by its help. Calibration outputs contain no competitive arm scores.
