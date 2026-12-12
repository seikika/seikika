# Evidence for independent reviews

The Seikika maintainers select the event, revision, subjects and authorized reviewer before collection. Use the [independent review procedure](README.md#independent-evidence). Retain the dated record, input roster, excerpts, calculations, exceptions and decision. The consumer checks the reviewer's qualifications, independence and authority for this event.

Use the contract in the [inventory](inventory.tsv). Clauses sharing a contract can use one receipt for the same review. Never combine evidence from different events. Each Boolean covers every applicable item. Report zero only after examining the complete set. Omit unsupported facts, including extrema over an unknown or empty population. An absent review or future event stays unknown.

## Scope and findings

* [Review inventory](review-inventory.yaml) complements [file coverage](review-coverage.yaml). Enumerate maintained source and tests by language independently of the review report. Exclude generated artifacts. Report the smallest count of distinct reviewed files across expected languages as `reported_files` and the total missing from the report as `unreported_files`. An omitted expected language contributes zero to that minimum.
* [Assessment integrity](assessment-integrity.yaml) and [review outcome](review-outcome.yaml) cover current and prior findings. Count missing supporting quotations and compare every closure with a fresh cited pass on the changed subject. A deleted record or edited verdict cannot close a finding. Record [exceptions](exceptions.yaml) separately.
* [Commit review](commit-review.yaml) checks the staged tree and matching trailer. Require proof that failures block the change and suggestions are clearly marked. For [task review](task-review.yaml), count destructive tasks that can execute without explicit confirmation.
* For the [package guide](package-guide.yaml), use a clean consumer checkout to locate the published guide and run its example with the distributed bundle. Retain its digest and observed result.

## Comparative benchmarks

Before scoring, record the claim, population, artifact, strongest rival, measurement unit, acceptance bar, shared resources and access to held-out inputs. The [protocol review](benchmark-protocol.yaml) must independently trace the task to the claim. Keep the replay command and observed grader outputs for a correct answer, a plausible shortcut that misses the target and a broken run.

For [execution](benchmark-execution.yaml), retain frozen commits, rendered prompts, raw observations and an audit of changes between rounds. A designer or product contributor to the round cannot adjudicate it. Set `sampling_met` only with three or more fresh runs per arm per phase, or with evidence that the scored path is entirely deterministic. Publish outcomes under [benchmark results](benchmark-results.yaml), including losses.

## Decisions over time

* [Feedback](feedback.yaml) needs a public hearing and appeal route with accountable reviewers. For [responses](feedback-response.yaml), declare the period and cutoff. Count decided cases with a reason. Measure acknowledgment and decision delays from filing, rounding elapsed seconds up. Count pending cases past either deadline as overdue. For each rule divide distinct subjects with objections by all its in-scope subjects, round the percentage up and take the maximum. An empty journal cannot demonstrate use.
* For [initiatives](initiatives.yaml), count areas lacking a linked standard and record the highest active goal count per area and longest duration in days. For [closure](initiative-closure.yaml), count goals over 30 days without a milestone and met goals left open. Record the maximum days past due for active goals, zero when the complete roster shows none overdue.
* Before release, [local security](local-security.yaml) needs tests of execution time limits and operating system access to sensitive state. For [release advisories](release-advisories.yaml), compare live and pinned scans on identical candidate lockfiles. Keep both database identities and count findings without a recorded owner decision.
* After release, compare [retrospectives](release-learning.yaml) with an independent roster including interrupted and failed attempts. Each entry needs an owner, source, revision and due date. Record intervention effects, the result of earlier improvements and the next action.
