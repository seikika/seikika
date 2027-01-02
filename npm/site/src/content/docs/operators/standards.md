---
title: Track progress and change a standard
description: Track a scorecard goal, configure who can challenge a standard, and follow a scoped rejection through review and verification.
sidebar:
  order: 11
---

Keep a **scorecard** for an ongoing standard. Suppose you want every repository to reach silver. The scorecard tells you how each repository measures up. A **campaign** tracks progress toward silver across the whole set. A **track** groups related scorecards and campaigns in the report.

## Share a requirement across teams

Your teams can use different test runners if they agree on the counts each runner must supply. [Write a portable clause](/start/openclausespec/) and compare a failed requirement with an unavailable measurement in the [sample verification report](/standards/verification.html#catalog/Verification?view=cards).

Suppose you expect results from ten repositories. If one stops reporting, you still count all ten. If one has an approved exemption instead, you count nine.

The sample uses a draft integration built from source. The operator approves each clause edition, the expected subjects and the trusted producers. [Review the adapter and its limits](https://github.com/seikika/seikika/tree/main/integrations/portal) before adopting it.

## Track a goal with a campaign

Add this example to a manifest copied from the [repo portal starter](https://github.com/seikika/seikika/tree/main/examples/repo-portal-starter), as in [Gate pull requests](/operators/ci/). It uses the starter's existing `repo-hygiene` scorecard. Add a goal under `includes` with a level in `atLeast`, named `rules`, or both. When you add several includes, each entity must meet all of them for the campaign to count it as meeting the goal.

```yaml
campaigns:
  - name: repository-basics
    title: Repository basics to silver
    owner: group:maintainers
    targetPercent: 100
    includes:
      - scorecard: repo-hygiene
        atLeast: silver
```

From the checkout root, run the following with the [Seikika CLI and workspace connector](/start/install/). Use the same connector settings for the report as CI does.

```bash
seikika validate .seikika
seikika report .seikika --baseline .seikika/results.json --update
seikika campaign repository-basics --portal .seikika --baseline .seikika/results.json
```

Look for the number of repositories that meet the goal and how many were short at the recorded start. Commit the manifest and the reviewed baseline. The local command shows totals. In a running portal, use `seikika campaign NAME --url PORTAL_URL` with your credentials to see gaps for the entities you can view. You can also browse the **Campaigns** tab in a [static report](/operators/publish/).

In the Next edition, a running portal can remind the owners of what does not meet the goal yet. Give the campaign its dates and the days:

```yaml
    start: "2026-11-01"
    end: "2026-12-31"
    reminders: {start: true, daysBefore: [14, 3]}
```

Each owner gets one message in their [inbox](https://seikika.com/next/operators/notifications/) on each of these days. The owner is the group or user in an entity’s `ownership`, or in an `owner` field that holds the ID of one. The starter’s repositories have neither, so add an owner to the kind and its mapping first, or nobody is reminded.

The message says how many of their entities still fall short and names some of them. It disappears when all of them meet the goal. In the last seven days it has severity `high`, so [email](https://seikika.com/next/operators/notifications/#send-notifications-by-email) carries it too.

In the Next edition, a running portal with Postgres also draws the campaign over time: how many entities met the goal on each day since the portal began recording. A scorecard’s page shows its levels the same way, and an entity’s page lists what changed. The charts count the entities that the reader may see. [How long results are kept](https://seikika.com/next/operators/recover/#how-much-history-the-database-keeps)

## Review an intentional change

If a change makes a rule stricter, compare the old and new manifests with [Change a portal](/operators/portal/). Review the new findings with the scorecard owner. To accept expected regressions for one scorecard into the baseline, use the following from the checkout root. Replace `repo-hygiene` with the scorecard you changed.

```bash
seikika report .seikika --baseline .seikika/results.json --update --accept repo-hygiene
```

This accepts regressions for that scorecard. Regressions for other scorecards still fail the command. By default, campaigns that include the accepted scorecard record a new start. If a tool upgrade adds findings and you want those findings to count against the existing campaign start, add `--keep-campaigns`. Review and commit the baseline change, then rerun with `--ci`.

## Hear a challenge to the rule

Ask whether the team would still reject this requirement if it had enough time to implement it. If so, identify the disputed revision, scope and reason. The team may have evidence that changes the rule for everyone who inherits it. Keep the team’s position visible even if the accountable owner continues enforcing the gate. [How to hear an objection](/philosophy/dissent/#how-to-hear-an-objection) · [Standard rebellion playbook](https://github.com/seikika/seikika/blob/main/docs/design/standard-rebellion.md)

### Configure a source and delegate for this checkout

Run `seikika rebellion identity` and use the returned principal in the charter. Place this sample in `.seikika/rebellion-policy.json` and replace the identifiers with the exact rule, revision, entity and principals you operate. The issuer can identify a local, external, package or federated source. For a served portal use the `subject` that `GET /v1/me` returns to each person, spelled the same way.

```json
{
  "adopter": "payments",
  "assignments": [{
    "id": "release-contract", "issuer": "release-engineering",
    "standard": "release", "revision": "v1",
    "scope": "repository:payments", "scorecard": "release", "rule": "distribution-layout",
    "filers": ["affected-contributor"], "delegates": ["unix:1000"], "stewards": ["release-steward"],
    "appealOwners": ["independent-reviewer"], "gateOwners": [],
    "acknowledgeWithinSeconds": 86400, "decideWithinSeconds": 604800,
    "publish": true
  }]
}
```

`publish` permits a redacted summary to travel with a visible report. The case journal may contain private rationale and evidence references. Restrict access to the charter and journal in Git, CI and the served portal's writable storage. Use separate identities where an independent reviewer is required.

The example allows one day for acknowledgment and seven days for disposition. Before inviting filings, rehearse a case while the primary steward is away.

Give a backup steward access to the assignment, set `acknowledgeWithinSeconds` and `decideWithinSeconds` to the deadlines your team can staff, and tell filers who checks overdue cases and how to reach them privately. A missed deadline makes the case eligible for an appeal that a participant files.

Configure an `appealOwners` principal who can act independently of everyone who filed, declared rejection, appealed or made a source disposition on that case. A charter with empty steward or appeal roles still accepts filings when authorized, but the corresponding decision must wait for a reviewer to be appointed. On a single-person portal, disclose that limitation and identify an external reviewer if one is available.

Give affected contributors the `filers` role so they can raise a concern in their own name. Before inviting filings, tell contributors who serves as steward and appeal reviewer. Both can read the filer's account, reason and evidence reference. Anyone who can read the journal storage or a checkout containing the committed journal can read the entries there. Keep sensitive material in an access-controlled store.

Provide the contact and confidentiality terms for an independent reporting route if your organization operates one. A contributor who needs help outside the steward’s reporting line should be able to check that route before creating an attributed case. The portal form records a case as soon as the contributor submits it.

```sh
seikika rebellion assignments
seikika rebellion reject release-contract \
  --revision v1 \
  --reason "Without Cargo.toml, Cargo cannot discover this published crate."
seikika rebellion list
```

Run `seikika rebellion file release-contract --revision v1 --reason "…"` if your grant lets you raise a concern for the team to consider. Save the returned case ID. In a running portal, open **Standard decisions** or **Challenge standard** on a rule. API clients use `GET /v1/rebellion`, `POST /v1/rebellion` and `GET /v1/rebellion/{case}/history`. [Agent walkthrough for MCP](/agents/reads/#when-an-assigned-standard-conflicts-with-the-work)

### Review and verify a remedy

Use the appropriate principal at each step. Replace `CASE` with the original case ID and `HEAD` with the current event ID in the `case.head` field returned by `show` before each response.

1. **Steward acknowledges.** Inspect the history, restate the affected contract and reproduce the counterexample. For the manifest case, test whether Cargo discovers the package both with and without its root manifest.
2. **Steward decides.** Uphold the requirement with a reason, or correct, narrow, replace or retire it. Record the disposition. If the standard changes, publish the revision and identify which scopes should adopt it. Recording a decision in the journal does not install a new rule.
3. **Adopter verifies.** Install the applicable successor and rerun the original consumer operation and the portal report. If the score turns green but the consumer still fails, keep the case open and report the counterexample to the steward. Once the remedy works, append verification to the original case.

For example, a steward who has published a corrected revision can record the decision, and the affected adopter can subsequently record its own test result:

```sh
# Steward account, after investigating the objection
seikika rebellion show CASE
seikika rebellion respond CASE correct \
  --previous HEAD \
  --reason "The successor requires the root Cargo.toml that Cargo discovery reads."

# Adopter account, after installing the successor and rerunning Cargo
seikika rebellion show CASE
seikika rebellion respond CASE verify \
  --previous HEAD \
  --reason "Cargo found the package on the installed revision, and the rule passed."
```

A filer or delegate can appeal an eligible decision or an overdue hearing. An independent appeal owner can affirm a disposition or remand the case for another hearing. A gate hold requires a separate gate-owner grant, the installed rule digest and an expiry. The case's `gate` records its decision. The served portal's `effectiveGate` accounts for other obligations on the same target and is null for a superseded binding. Run `seikika rebellion --help` for the available commands.

In a federated report, read active rejections against the number of observed current assignments. A successor can have zero active rejections while the original revision retains a verified case. A missing report leaves the team's position unknown. [Observed two-team hearing](/philosophy/agent-trials/#when-two-teams-disagree-and-both-have-evidence)

## Record an exception for one finding

Use a **waiver** after your team accepts a specific rule failure on one entity. Add an entry under `waivers` with the `entity` ID, `scorecard`, `rule`, `decision`, `reason`, and `expires`, the last day it applies (`YYYY-MM-DD`). Use the decision ID as `decision`. Seikika checks for `../docs/decisions/DECISION_ID.md` relative to the manifest directory. To end the waiver when a file changes, add `until: [{file: PATH, sha256: HEX}]` with the file's SHA-256.

Resolve each `until.file` from the directory that contains the manifest. For `.seikika/seikika.yaml`, the file `dist-workspace.toml` at the repository root is `../dist-workspace.toml`. From the checkout root, run `sha256sum dist-workspace.toml` (or `shasum -a 256 dist-workspace.toml` on macOS). Replace the example's 64 zeros with the first field of the output, keeping the quotes. Use your own decision, target and expiry date.

```yaml
waivers:
  - entity: workflow:.github/workflows/release.yml
    scorecard: maintainer-ci-security
    rule: no-medium-findings
    decision: D01M8Z2FXGPT86NTKBEAVKGYMW1
    reason: The generated template's findings are reviewed and accepted until the next upgrade.
    expires: 2027-03-31
    until: [{file: ../dist-workspace.toml, sha256: "0000000000000000000000000000000000000000000000000000000000000000"}]
```

After its expiry, or once a pinned file changes, the waiver stops applying: the rule fails again and Seikika prints a `WARN waiver … no longer applies` line saying why.

Run `seikika validate` and review the report. The rule counts as waived when it fails, and its evidence stays visible. Once the underlying finding is fixed, remove the waiver and check the result with the CI gate.

See [scorecard outcomes](/concepts/scorecards/) for how failures, unknown results, and waivers affect the report.

For a requirement agents encounter during editing, use the team's recent findings to decide whether a generated skill would help. [Choose and test a standard-derived skill](/operators/compiled-skills/)
