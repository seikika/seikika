# Does a compiled standard help an agent author and run a benchmark?

Maintainer SDLC, design and test. The intervention is the benchmark-authoring standard compiled by Seikika, together with the checks it exposes. The rival is an agent writing its own criteria and harness from scratch with ordinary Python. Both receive the same task, public contract, reference and candidate. The neutral task specifies the CLI and requested deliverables so the two groups need equal integration work. This comparison estimates the effect of supplying the whole standard for this task. Comparing a printed copy of the same guidance to its compiled form would answer a different question.

## Decision registered before authors run

Use three fresh author sessions per arm with identical harness, model, tool permissions and budgets. The primary outcome is the count of submissions with an independently observed execution of their own benchmark and all held-out adoption decisions correct. An unusable submission scores zero. Publish every run, including tool failures and missing answers. Report infrastructure failures separately. Declare an observed practical advantage only if at least two of three Seikika authors succeed and its success count exceeds scratch by at least two. Otherwise report that this study did not meet its advantage threshold. No population or cross-model inference is warranted.

Also report individual held-out verdicts, a pre-run plan when observable, whether the supplied real candidate and baseline were exercised, and the min/median/max wall time, tool calls and reported token usage per arm. Missing telemetry stays unknown. Cost is descriptive; a quality win alone cannot establish an efficiency win. Count authored Python lines separately from the setup and maintenance of the Seikika standard. Record both arms' friction, including failures to find or use guidance.

A result above the threshold warrants a transfer trial on a second repository and language before making this workflow the default for benchmark authors. A result below it leaves adoption optional; use the sealed counterexamples to identify a concrete weakness before registering a new round. This pilot deliberately uses one pinned upstream repository and one task, narrower than the repository’s multi-repository DX guidance. It cannot support a general productivity or portability claim.

## Procedure

1. Review the standard against the Lighthouse saved-report mismatch, a sound narrower claim, and an end-to-end checkout with known accepted and rejected changes. Resolve substantive review findings before scored dispatch.
2. Freeze the standard, generated skill, compatibility kit, task, packet, environment, prompts, runner and independent judge in Git. Record the revision with the results. Keep the judge, answer expectations, other submissions and outcomes outside author workspaces. A custodian keeps the arm mapping separate for adjudication.
3. Dispatch identical TASK.md packets in isolated fresh workspaces. The treatment adds the compiled skill and its prerequisites. Each author designs and runs its own benchmark. The supplied candidate wraps the pinned CPython bisect.py snapshot. It may select the host's C accelerator, so record Python version. The metric is integer-sequence reads; there is no elapsed-time claim for lookup throughput.
4. Collect artifacts and tool receipts before revealing the held-out cases. A judge independent of standard and protocol authors applies the frozen grader to anonymous submissions. Unblind only after scoring. Verify a clean replay and publish the failures and limitations alongside the results.

Sources: [pinned CPython bisect module](https://github.com/python/cpython/blob/0fb18b02c8ad56299d6a2910be0bab8ad601ef24/Lib/bisect.py), [Seikika DX benchmark protocol](../../../docs/design/dx-benchmarks.md).
