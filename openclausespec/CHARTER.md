# OpenClauseSpec charter

OpenClauseSpec gives independent authors and implementers a common way to describe an obligation and reach a reproducible decision from the same facts. **The project applies its standards to itself, including the standard that governs how we write standards.**

## An open interface

A rule can begin in one repository. People should be able to read its purpose, understand the evidence it needs, correct a violation and share it unchanged. Its meaning must survive a change of tools, producer or operator. The [format](FORMAT.md) must remain usable without Seikika, a central registry or a particular runtime.

Keep identities stable, editions distinguishable and measurement meanings explicit. A change to how a fact is interpreted needs a new evidence contract. Document the expected result when evidence is missing. Preserve human judgment for claims the examples cannot establish.

## Our own standard of evidence

The OpenClauseSpec maintainers own the [example clauses](examples/), [conformance cases](vectors.json) and [reference evaluator](reference.py). Our [behavior clause](examples/behavior.yaml) applies to every one of those clauses, itself included. Each needs a passing example, an unknown example and an isolated failure for every requirement. All observed decisions must agree with their expected outcomes.

Run `mise run check` before accepting a change. The reference evaluator checks the expected inventory and [accepted policy digest](behavior.sha256), then measures the examples and applies the same clause to all of them. Failure or missing evidence requires resolution. This is the project's publishing practice. Other adopters choose their own governance policy.

For changes to decision semantics, publish discriminating examples and compare an independent implementation with the reference. Explain disagreements before claiming portability. Reviewers must also check that the examples and executable comparisons reflect the words people read.

## Authority to amend

A candidate cannot approve itself. Evaluate it under the previous policy as well as under its own rules. Show the old and proposed outcomes, compatibility impact, rationale and any remaining uncertainty. A maintainer independent of the proposal reviews changes to the charter, policy, examples, inventory or evaluator. Record the decision and any deliberate relaxation in the review before updating a pin.

Use the last accepted revision as the source of the review policy. The in-repository digest alone cannot protect against a change that rewrites both the rule and its pin. The first adoption and subsequent amendments depend on accountable human review.
