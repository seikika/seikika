# Can assessment feedback improve what a reader can do?

The detection benchmark scores reviews of existing drafts. This authoring trial instead gives fresh writers a defective draft and grades the commands a reader receives after the edit. Each writer works in its own checkout. The guide and intervention arms share the consumer, initial command receipts, writing guide and installed CLI. The intervention includes a four-criterion assessment of the starting draft and the generated writing skill. A fresh failing assessment and a gold structural result coexist in that input.

## Reproduce the trial

Use Python 3.12+, Git and the source-built CLI and workspace connector. Set `SEIKIKA_BIN` to the absolute path to the CLI; its workspace connector should live beside it. Keep `ac0522c9` in Git history for the original content. From the checkout root run the preparation script once per fresh writer:

```sh
python3 experiments/writing-assessments/authoring/trial.py prepare /tmp/new-writer --arm skill --product
```

Use `--arm guide` for the comparison. Give each writer its directory, instructions to source `./tool-env`, and the identical assignment in `task.txt`. The script supplies the actual flawed-page command observations to both arms. The incoming structured review in the skill arm was authored against the starting page, source contract and those observations. It is a test-operator judgment; the CLI stores and reads it without calling a model.

```sh
python3 experiments/writing-assessments/authoring/trial.py grade /tmp/new-writer
```

The grader reconstructs a consumer in temporary storage and interprets the saved page independently of the author's handoff. It does not run shell fragments or trust a writer's claimed exit status. For supported, single-line Seikika and Python examples it checks the actual CLI output and the consumer exit in three states. The original draft failed all three states; a valid repaired command pair passed all three in calibration. Inspect any otherwise valid invocation outside the supported grammar separately. Timing includes orchestration; uninstrumented model token counts remain unavailable.

## Observed results

| Arm | Fresh writers | Reader tasks passed | Six structural rules passed | Editorial state after edit | Approximate elapsed seconds, min / median / max |
|---|---:|---:|---:|---|---|
| Canonical guide and scoped CLI | 3 | 3 | 3 | Missing in all three | 50 / 60 / 63 |
| Generated skill and incoming assessment | 3 | 3 | 3 | Stale in all three | 60 / 61 / 65 |

All six outputs named the consumer working directory and gave working commands. Each independently reconstructed consumer passed the intended happy path, failed the size rule only when over limit, and failed the functional test only when the arithmetic was wrong. All six writers invoked the scoped CLI. The incoming assessment remained a review of the original page; none of the writers received an automatic editorial pass on their revised page. This run used one agent configuration in fresh contexts. The elapsed observations include orchestration, approximate to a few seconds, and cannot establish a speed difference. Provider token use was unavailable.

This is a ceiling case against a capable comparison: the customer README documents the release test and recipe, and both arms have an accurate receipt showing the original CLI command failed. Three writers per arm on **one** task demonstrate usable workflows but cannot establish a general repair advantage. The grader checks functional commands and the named directory. It does not judge all prose or rendered accessibility.

The case calibration, product input hashes, six output pages, handoffs, direct command logs, measured exit codes and structural/editorial state are preserved under [evidence](evidence/sessions.json). One preparation correction synchronized the focused portal's canonical assessment directory across the six checkouts, before the intervention sessions started. The guide-only w21 tracked diff therefore also lists the portal configuration. Its bytes match the other five checkouts. A researcher exercised w68's fixture before assignment, removed the preparatory log entries and used the direct binary for later grading.
