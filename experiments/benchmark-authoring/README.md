# Author a benchmark that can disprove its claim

Before collecting a scored run, write down what a user should be able to do if the claim holds. Then ask whether someone could pass the proposed benchmark while that outcome is still broken. Give the grader that case.

For example, a saved Lighthouse report can show that an agent interpreted a mobile performance budget correctly. The same bytes can accompany a checkout that loses an order. For a claim about completing checkout, submit an order, inspect the committed items and time the response under the stated conditions. Test both a slow correct checkout and a fast incorrect one. Keep a fast working checkout as the positive control.

## Use the standard

- Start with the [compiled authoring skill](../../.agents/skills/author-benchmark/SKILL.md) before writing or running the benchmark. The [Seikika consumer portal](../../.seikika/author-benchmark/) defines how proposals are assessed.
- Read the [calibration guide](calibration/README.md) and run its checkout probes locally. Inspect the [review of both proposals](calibration/judgment.md) for examples of sound and unsupported claims. Authors can use the examples with Python alone.
- Test the program that admits a benchmark's conclusion with `python3 test_claims.py` from this directory.
- For a comparison of agent workflows, freeze the task, decision rule, grader and inputs. Keep outcomes for unsuccessful runs and publish the baseline alongside the intervention. Record whether the work produced an answer and whether that answer was correct. Check whether an answer can pass because it mimics a particular implementation, exploits privileged information or optimizes a proxy.
- Retain a short human or agent review of the claim, measurement scope, comparison and limits. A successful replay can establish what the program did. A reviewer still needs to judge whether that behavior answers the proposed question.

The [authoring study](study/PROTOCOL.md) applies this workflow to a different problem. Fresh authors must design and run an insertion-point lookup benchmark. An independent evaluator can replace the subject and observe the benchmark's decision.

Neither arm met the registered advantage threshold. [Read the results and reproduce the independent verdict](study/RESULTS.md).
