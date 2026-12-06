---
name: rebellion
description: >-
  Assess whether to adopt a standard, declare a scoped rejection, or review an existing objection. Use when a local, package, external, or federated standard raises questions about rollout delay, evidence, or gate authority.
---

# Adopt or challenge a standard

1. Read the requirement, its source and its intended outcome. Inspect the affected code, run a small test, and check the portal report. An agent can challenge a passing rule. If the rule achieves its goal here at a reasonable cost, implement it and run the relevant project and portal checks. Keep ordinary rollout work in its existing tracking system.
2. Ask whether more time to implement the requirement would resolve the objection. If so, record the blocker and the next milestone. If the requirement itself has a defect, name the assignment, revision, affected scope and observed consequence. Include counterevidence or uncertainty when useful.
3. Run `seikika rebellion identity` to identify the local account and `seikika rebellion assignments` to read the portal's bindings and roles. Examples assume the portal is in `.seikika`. Pass `--portal DIR` for a different portal. Use `seikika rebellion list` to check for an existing case.
4. Use `seikika rebellion file` to raise a challenge or `seikika rebellion reject` to make a deliberate declaration for an adopter you represent. Select the exact revision you investigated. Give a concise reason and an inspectable evidence reference. Process arguments may appear in logs. Keep sensitive evidence in its access-controlled store.
5. Save the returned case ID. Use `seikika rebellion show` for the latest state, current event ID and visible history. Declaring rejection leaves the observed result and gate distinct. A waiver accepts an individual failure. Altering a baseline changes the evidence available to everyone.

```sh
seikika rebellion reject build-layout --revision v3 --scope project:editor \
  --reason "The build regenerates this file and discards the prescribed edit." \
  --category wrong-scope --evidence tests/generated-output.test
seikika rebellion show CASE
```

## Challenge a governing requirement

For an adoption mandate, framework convention or package default, identify the issuer and affected definition at their respective immutable revisions. Find the charter assignment with `metaStandard`. The issuer can be a maintainer, operator or package author. File the challenge with `--subject-revision` and prepare the steward draft with `seikika rebellion show CASE --handoff --public-summary TEXT`. Review the disclosure before delivering through the authorized queue. If the CLI or charter is unavailable, use the issuer’s issue or private hearing process. For a project-owned requirement use the [hearing template](https://github.com/seikika/seikika/issues/new?template=meta-standard-hearing.md).

## Review and enforcement

Use `seikika rebellion respond CASE ACTION --previous HEAD --reason TEXT` after reading the current case. The steward can acknowledge, uphold, correct, narrow, replace or retire. A filer or delegate can appeal a decision. An independent appeal owner can affirm or remand. The adopter can withdraw its stance or verify the fix by rerunning the original counterexample. Write the reason for a ruling so the adopter and case participants can read it. Put private supporting material in the evidence reference.

To permit a local hold, operators run `seikika rebellion digest SCORECARD RULE` on the installed portal and review the resulting rule digest in the assignment charter. A delegated gate owner can append a scoped `hold` with a future `--until` in Unix seconds and an interim control in the reason. The CLI case field `gate` describes the decision recorded for that case. The ratchet checks the installed rule digest and requires a hold for every obligation on the same target. Inspect the report verdict to see which regressions the ratchet holds. In a served portal, `GET /v1/rebellion` and MCP `standard_decisions` expose the current target’s `effectiveGate` alongside the case decision. A superseded binding has no current gate and returns null. Expiry or a `restore` event ends the case’s hold.

Commands print JSON on success (exit 0). On error, the command exits 2 and names the denied role, stale predecessor, or invalid request. On conflict, reread the history. Preserve an explicit `--event-id` and the original predecessor for retrying a particular operation. An agent seeking authority should ask the named owner through the portal's review process. Protect the charter and case storage using the operator's normal change controls. Agents sharing an OS account share that account's local delegation. Give distinct actors authenticated portal identities or separate OS accounts.
