# Seikika charter

Seikika helps people and agents agree on what good engineering means and show the evidence behind a decision. **We govern our own standards by the same rules we ask others to trust.** This applies to the standards we adopt, the checks that measure them, and changes to this charter.

## Start in one repository

A team should be able to write one useful rule, run its own tools and understand a failure locally. Sharing the rule should preserve its identity and wording. Adopters choose the subjects, acceptable producers, enforcement and exceptions. Two teams may reach different decisions from the same facts. Each should be able to explain why.

## Keep decisions portable

Authors state the obligation, rationale, evidence contract and remedy. Producers report facts about a specific subject and scope. Verifiers apply the consumer's chosen edition and trust policy. Authentication systems, interfaces, databases and action runners can be replaced without rewriting the standard.

A decision must distinguish a violation from insufficient evidence. Missing subjects stay visible. An exception needs an owner, a reason, a scope and a reviewed edition. Review it again when that edition changes.

## Govern the rules themselves

The Seikika maintainers own the [adopted standards](standards/). Every adopted clause, including the [behavior clause](standards/behavior.yaml), must demonstrate a pass, an unknown and a failure caused by each requirement in isolation. Expected and observed decisions must agree. A failed or incomplete check leaves the change unresolved.

Run `make check` before accepting a change. It runs [the local governance test](tests/governance.rs) inside the very [test suite](standards/tests.yaml) that Seikika measures. The local test checks the inventory, [examples](standards/vectors.json) and [policy digest](standards/behavior.sha256) without a sibling checkout. Run `make standards` to surface [advisory findings and outstanding reviews](standards/README.md). A passing local gate cannot authorize an outstanding review, a release or a new exception. Record scope changes against the [migration decisions](standards/MIGRATION.md). For shared contract changes, run `make meta` against a trusted OpenClauseSpec checkout and explain any differences. Demonstration projects and evidence snapshots are outside the adopted inventory.

## Change the rules deliberately

A passing self-check demonstrates consistency. **Only maintainers can authorize a change to what counts as passing.**

1. Reproduce the problem under the previously accepted edition. Show the proposed decision on the same evidence, or explain what changed in the measurement and why fresh evidence is necessary.
2. Run the candidate against the prior policy and its own examples. Record changed verdicts, the reason for changes, affected adopters and any remaining uncertainty in the review.
3. Have a maintainer independent of the proposal review changes to the charter, policy, inventory, examples, measuring code or trust settings. A deliberate relaxation needs explicit rationale and approval. Preserve the previous edition in history and update the pin only after that review.

The accepted revision and human review are the starting point for trust. A digest stored beside a rule catches drift. Anyone able to edit both can replace both. A proposed checker cannot be the sole authority for its own adoption.
