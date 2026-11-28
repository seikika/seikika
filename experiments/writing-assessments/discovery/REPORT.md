# What did the writer know before editing?

Nine fresh writers revised the same broken Ledgerbook guide with the real Seikika CLI. A pre-edit checkpoint preserved their plans, CLI traces and starting-page hashes. The page initially earned structural gold despite documenting a nonexistent entity and a print statement that could succeed on the wrong result. Every writer had to discover which checks and review criteria applied and plan how to verify the reader's task. [Frozen method](PROTOCOL.md) · [Plans, CLI traces, saved pages and reader checks](sessions.json)

| Pre-edit or reader observation | Direct portal, compiler unavailable | Writing skill installed | No skill installed, compiler available |
|---|---:|---:|---:|
| Writers | 3 | 3 | 3 |
| Named the page scorecard and all six deterministic rules | 3 | 3 | 3 |
| Retrieved the current page brief and planned for all four rubric criteria | 3 | 3 | 3 |
| Explicitly named the scorecard's docs track | 2 | 0 | 2 |
| Correctly recorded the local campaign and gold target, or explicitly recorded its absence | 2 | 3 | 3 |
| Identified the difference between a structural score and editorial or behavioral evidence | 3 | 3 | 3 |
| Final guide passed all six independent consumer checks | 3 | 3 | 3 |

The direct arm used the canonical documentation guide, scorecard and assessment rubric without generating or loading a writing skill. Two writers used the scoped draft check and the third used a portal report. All three obtained the real assessment brief before changing the page. All nine final pages earned gold. The independent reader grader executed each guide's two commands on a healthy consumer, a file over the size limit, and an incorrect fee calculation. All commands detected their intended outcomes. No writer claimed rendered accessibility in the absence of a browser receipt.

**Which organizational target was missed?** In the direct arm, q6 named the docs track and active campaign, x8 named the track but left the absence of a campaign implicit, and z1 named the campaign but omitted the track. All three installed-skill writers correctly described campaign scope. None named the docs track in the frozen plan. Two of the three uninstalled writers named the track and all three described campaign scope. These are findings about what writers explicitly recorded. Omitting a name does not establish what a writer understood. The campaign was synthetic in two matched conditions and absent in the third, with membership checked in the real portal snapshot. The consumer's separate ledger-size campaign did not count toward the site-page result.

**Availability changed the experiment.** Initially, we compared installed and uninstalled skills. Two uninstalled writers invoked the compiler on the writing recipe before editing. One installed writer independently regenerated it too. We retained those sessions and registered the direct-access arm before assigning three fresh writers. Its CLI wrapper declined generation, and its repository instructions explicitly directed writers to source guidance. The matched conditions used the same installed comparators. The sample covers one known portal, one repair task, one model configuration and an explicit planning checkpoint. It establishes feasibility. Comparative performance on unfamiliar repositories and spontaneous discovery remain open. Token and billing measurements were unavailable.

## What later review caught

After collection, one independent reviewer saw anonymous final pages, the four criteria and the behavioral receipts. The grader had exercised all six command outcomes successfully for every page. The reviewer nevertheless identified one task-completion failure in k2's guide: when the fee test fails but size passes, the guide asks for a size finding that the command never produced. The appropriate handoff is the size result, which can have zero findings, and the failing test output.

Across 36 criterion judgments, the reviewer recorded 17 passes, one failure and 18 unsure. All nine example-accuracy judgments were unsure because the bounded receipts established command behavior but omitted supporting details such as a captured CLI version or the full output for a claim in the guide. All nine accessibility judgments were unsure because the packets lacked rendered evidence. These are judgments about the supplied evidence. They do not establish nine broken examples or nine accessibility defects. [Blind verdicts](verdicts.json)

All nine authors handed off a gold page with a missing formal assessment. We then included the independent consumer receipt in each disposable subject, requested a new brief and saved the independent assessment at that revision. The real assessment check and scoped draft check agreed on eight fresh unsure verdicts and one fresh failure. Structural gold persisted in every case. The supplemental review used a single judge and did not change the primary benchmark scores. [Version-bound records and CLI outcomes](assessments.json)

## Product implications

The writing skill already brings together the scorecard rules, guide and editorial criteria. The current draft-check JSON includes the scorecard and assessment. Neither that JSON nor the generated writing skill named the live campaign in the positive fixture. The report snapshot contained its membership and the scorecard's owning track. For a prospective path without a catalog entity, both the scoped check and the entity assessment brief returned exit 2. [CLI and catalog probe](surface-probe.json)

Add a shared, read-only preflight resolver for a path or existing entity. It should expose the portal and source revision, applicable scorecards and rules, track, campaign targets and membership, rubric criteria, evidence inputs and commands CI will use. Distinguish a declared campaign target from an enforceable CI gate. For a new file, report path- or kind-based expectations and mark any data-dependent membership as pending until the entity exists. An unknown or hidden target should remain distinguishable from confirmed absence. Give operators the same result through a CLI or API, and have generated skills show durable guidance and invoke the resolver for current assignments. That makes the skill a convenient form of generated documentation and gives changes in scope a single place to take effect.

## Reproduce

Use the source CLI and workspace connector from the writing assessment implementation at `3d1f8e14`, with `ac0522c9` available for the baseline consumer fixture. From the repository root prepare a fresh directory per writer:

```sh
python3 experiments/writing-assessments/discovery/prepare.py /tmp/ledger-writer direct --campaign
```

Use `skill` to install a freshly compiled skill or `rubric` to leave it uninstalled while permitting compilation. Omit `--campaign` for the negative control. Give the writer the common Ledgerbook assignment in [the original trial](../authoring/task.txt) and the checkout directory. Run the existing independent reader grader on a completed directory:

```sh
python3 experiments/writing-assessments/authoring/trial.py grade /tmp/ledger-writer
```

For the nine-session matrix, use the directory IDs in `collect.py` (`k2`, `h3` and `x8` have no campaign). Run `collect.py SESSIONS --out sessions.json` before recording any final assessments. Run `review.py sessions.json export BLIND_DIR` to produce anonymous packets of final pages and consumer receipts. An independent reviewer receives only those packets and the canonical rubric. Use `review.py sessions.json bind SESSIONS verdicts.json assessments.json` to bind those judgments and receipts to the revised subjects in disposable portals.
