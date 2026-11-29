# Writing defect detection

This evaluation compares the existing site scorecard, the owner guide alone and the owner guide with a bound rubric. The evidence and intended reader task are identical across reviewer arms. The behavioral repair trials and assessment freshness checks answer different questions.

## Results from 30 paired families

| Detection arm | Defects found per repetition | Critical defects found | Healthy passages failed | Abstentions | Correct primary criterion on the 30 defects |
|---|---:|---:|---:|---:|---|
| Six structural checks | 0/30 | 0/8 | 0/30 | 0 | No editorial attribution |
| Reviewer with the guide | 30/30 in all three | 8/8 in all three | 1/30 in all three | 0 | 30, 30, 30 |
| Reviewer with the guide and rubric | 30/30 in all three | 8/8 in all three | 1/30 in all three | 0 | 30, 26, 30 |

The twelve detector sessions used one inherited model configuration, with three repetitions per arm and no cross-tier comparison. Both review arms met the numerical detection bars. Their binary decisions matched on every passage in every repetition, so the observed incremental accuracy of the rubric was zero. The paired family bootstrap interval [0, 0] reflects the absence of observed differences in **this** sample; it cannot establish equivalence in production. Both review arms had 96.77% precision and 100% recall on the frozen labels. A Wilson interval for the distinct 30 defective families is 88.65%–100% for recall; for false failures on the distinct 30 healthy families it is 0.59%–16.67%. These ranges extend beyond the proposed thresholds. In rubric repetition two, four authority mismatches were labeled task-completion rather than audience-fit, although they were detected. Retain reasons and allow secondary criteria when those concepts overlap. [Run metrics](detection-results.json) · [Reviewer outputs](runs) · [Structural receipts](structural.json)

**Disputed evidence in the holdout.** Every reviewer challenged the nominally healthy scorecard-filter example F06. Its help receipt selected the declaration for `--rule`, whose prose also mentions `--outcome`. The draft gives the actual `--outcome` option but did not have its definition in the packet. Dropping this disputed *pair* as a sensitivity check gives both review arms 29/29 and zero false failures on 29 healthy cases. The frozen score above remains primary. After scoring, a separate extractor matched the option declaration column exactly, captured both related help lines and reran the two unchanged passages with five distractors each. Two fresh blinded diagnostic readers accepted `--outcome` and rejected `--result`. This targeted repair is a calibration result, not additional locked holdout evidence. [Separate receipt and decisions](calibration-results.json)

**Independent labels.** Two fresh readers labeled each of the 40 scenario passages, split across four isolated sessions so a reader could not see the opposing variant. They agreed on all binary verdicts with each other and the frozen labels (κ = 1). Both readers assigned two failed passages to example-accuracy where the designer chose task-completion. A separate blind adjudicator judged the missing checkout step primarily a completion failure and the wrong selected entity primarily an accuracy failure. Both categories fit each passage. All original labels and the competing explanations are preserved. The other 20 passages have executable CLI parser or package-suite oracles; F06 demonstrates that an executable fact still needs the right evidence attached. [Label audit](label-audit.json) · [Adjudication](readers/adjudication.jsonl)

**Observed cost.** The 12 detector sessions produced 360 decisions across 60 unique excerpts. From simultaneous preparation of input directories to last saved output, elapsed batch time was 282.56 seconds including scheduling. Median and p95 time from an input directory becoming ready to its output appearing were 125.18 and 282.56 seconds. These are queue-inclusive partial-batch completion times, not per-review latency. File input and output bytes are recorded; provider tokens, billing and per-inference times were unavailable. These data support no cost advantage for either review arm. [Timing observations](dispatch-timing.json)

## Reproduce the structural baseline

Use a checkout containing commit `ac0522c9525ecef6266230ee933f424ec119947b`, Python 3.10 or newer, the source CLI and its workspace connector built next to it. From the project root:

```sh
python3 experiments/writing-assessments/holdout.py --cli target/debug/seikika --output /tmp/writing-corpus
diff -r experiments/writing-assessments/corpus /tmp/writing-corpus
python3 experiments/writing-assessments/structural.py --cli target/debug/seikika --output /tmp/writing-structural.json
python3 experiments/writing-assessments/score.py --structural /tmp/writing-structural.json --output /tmp/writing-baseline.json
```

The freeze step queries the CLI help for each factual spelling, tries the rejected spelling, and executes two package fixture suites. Run it against the pinned package source and a compatible source CLI. Interface drift that changes evidence or stops a spelling from being a defect should trigger a new frozen corpus. The structural runner exports the original writing portal, rules, guide and site configuration from the named Git revision into a disposable directory. Each trial installs one draft at a real, reachable route and uses the saved entity through `seikika skills check`. It checks the six structural rows and records their outcomes and elapsed time. The temporary directory is removed on exit.

## Repeat the reviewer comparison

For each arm and repetition, independently assign one fresh reviewer to shard A and one to B. Give the reviewer only the shard, canonical writing guide and a common task. Provide the bound rubric only in the rubric arm. Keep the fixture generator, gold, scores, other reviewers' outputs and paired shard out of the review context. The common task is to judge each bounded passage for the given reader's task against its evidence. A missing whole-article section is outside the passage judgment.

Each review file is newline-delimited JSON with one entry per ID. The verdict is `pass`, `fail` or `unsure`, accompanied by a grounded reason. A pass has a null criterion. A failure uses one of `audience-fit`, `task-completion`, `example-accuracy` or `accessibility`. Put the files for one model configuration in a directory using the names `guide-1-A.jsonl` through `rubric-3-B.jsonl`. Never edit the outcomes to satisfy the grader; an invalid record is a run issue.

```sh
python3 experiments/writing-assessments/score.py --runs /path/to/decisions --output /tmp/writing-detection.json
```

The scorer verifies the three frozen file digests, enforces unique and complete decisions, records critical misses and provides uncertainty intervals. Paired accuracy differences keep all repeated observations within the original 30 families. Repeat agreement is reported as raw agreement and Cohen's kappa. A constant classifier has no defined kappa when expected agreement is one. Read reason text and case-level disagreements before treating an overall failure call as correctly localized; exact criterion metrics give a second view.

## Interpretation

All 60 passages received six passes and gold from the structural scorecard in 7.146 seconds. This gives it zero defect recall, zero false failures on healthy passages, and eight critical misses. The absence of structural regressions in this corpus is deliberate. The scorecard measures real structural concerns on other inputs. The full-site evaluation and historic replays exercise those concerns separately.

A perfectly scored pilot still leaves substantial uncertainty. With 30 independently scored defective families, 30/30 detection has a Wilson 95% interval of approximately 89%–100%. With eight critical cases, catching all eight cannot establish a low production miss rate. Synthetic audience, task and accessibility scenarios deliberately provide relevant evidence to the reader. They measure interpretation with evidence in hand. Reading real authors' documents, gathering missing evidence, independently rendering pages, or deciding whether a disagreement warrants a new binding requires further validation. See the [frozen methods](PROTOCOL.md) and the [existing writing replay](../writing-skills/README.md).

## Supplemental browser controls

After freezing labels, `render-controls.cjs` exercised observable assumptions for the seven accessibility scenarios in a real Chromium process: badge text, image accessible names, duplicate link names, keyboard activation, monochrome print labels, a clipped decision column at 375 pixels and a visible completion status. The fixtures intentionally model the supplied environments. They do not claim that Seikika's production UI has those defects. The blind reviewers used the original frozen evidence, not the browser audit. After installing the report-ui Playwright dependency and Chromium, run:

```sh
CHROMIUM_BIN=/usr/bin/chromium node experiments/writing-assessments/render-controls.cjs /tmp/writing-render.json
```

All browser assertions passed. [Observed browser results](render-controls.json)
