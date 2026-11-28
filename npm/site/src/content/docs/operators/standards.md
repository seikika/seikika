---
title: Track progress and change a standard
description: Use campaigns to track a scorecard goal and record reviewed changes to standards.
sidebar:
  order: 11
---

Keep a **scorecard** for an ongoing standard. Use a **campaign** to track a specific goal over the scorecard's results, such as moving every repository to silver. Use a **track** if you want to group related scorecards and campaigns in the report.

## Track a goal with a campaign

Add this example to the manifest from the [repo portal quickstart](/start/quickstart/). It uses the starter's existing `repo-hygiene` scorecard. Add a goal under `includes` with a level in `atLeast`, named `rules`, or both. When you add several includes, each entity must meet all of them for the campaign to count it as meeting the goal.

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

From the checkout root, use the [0.2 source CLI and workspace connector](/start/install/#build-from-source). Keep your report connector settings consistent with CI.

```bash
seikika validate .seikika
seikika report .seikika --baseline .seikika/results.json --update
seikika campaign repository-basics --portal .seikika --baseline .seikika/results.json
```

Look for the number of repositories that meet the goal and how many were short at the recorded start. Commit the manifest and the reviewed baseline. The local command shows totals. In a running portal, use `seikika campaign NAME --url PORTAL_URL` with your credentials to see gaps for the entities you can view. You can also browse the **Campaigns** tab in a [static report](/operators/publish/).

## Review an intentional change

If a change makes a rule stricter, compare the old and new manifests with [Change a portal](/operators/portal/). Review the new findings with the scorecard owner. To accept expected regressions for one scorecard into the baseline, use the following from the checkout root. Replace `repo-hygiene` with the scorecard you changed.

```bash
seikika report .seikika --baseline .seikika/results.json --update --accept repo-hygiene
```

This accepts regressions for that scorecard. Regressions for other scorecards still fail the command. By default, campaigns that include the accepted scorecard record a new start. If a tool upgrade adds findings and you want those findings to count against the existing campaign start, add `--keep-campaigns`. Review and commit the baseline change, then rerun with `--ci`.

## Hear a challenge to the rule

Ask whether the team would still reject this requirement if it had enough time to implement it. If so, identify the disputed revision, scope and reason. The team may have evidence that changes the rule for everyone who inherits it. Keep the team’s position visible even if the accountable owner continues enforcing the gate. [How to hear an objection](/philosophy/dissent/#how-to-hear-an-objection) · [Standard rebellion playbook](https://github.com/seikika/seikika/blob/main/docs/design/standard-rebellion.md)

### Configure a source and delegate for this checkout

Use the source build that includes `seikika rebellion`. Run `seikika rebellion identity` and use the returned principal in the charter. Place this sample in `.seikika/rebellion-policy.json` and replace the identifiers with the exact rule, revision, entity and principals you operate. The issuer can identify a local, external, package or federated source. For a served portal use the authenticated subject for each role.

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

The example allows one day for acknowledgment and seven days for disposition. Before inviting filings, rehearse a case while the primary steward is away. Give a backup steward access to the assignment, set `acknowledgeWithinSeconds` and `decideWithinSeconds` to the deadlines your team can staff, and tell filers who checks overdue cases and how to reach them privately. A missed deadline makes the case eligible for an appeal that a participant files. Configure an `appealOwners` principal who can act independently of everyone who filed, declared rejection, appealed or made a source disposition on that case. A charter with empty steward or appeal roles still accepts filings when authorized, but the corresponding decision must wait for a reviewer to be appointed. On a single-person portal, disclose that limitation and identify an external reviewer if one is available.

Give affected contributors the `filers` role so they can raise a concern in their own name. Before inviting filings, tell contributors who serves as steward and appeal reviewer. Both can read the filer's account, reason and evidence reference. Anyone who can read the journal storage or a checkout containing the committed journal can read the entries there. Keep sensitive material in an access-controlled store.

Provide the contact and confidentiality terms for an independent reporting route if your organization operates one. A contributor who needs help outside the steward’s reporting line should be able to check that route before creating an attributed case. The portal form records a case as soon as the contributor submits it.

```sh
seikika rebellion assignments
seikika rebellion reject release-contract --revision v1 \
  --reason "Removing Cargo.toml prevents Cargo from discovering this published crate."
seikika rebellion list
```

Run `seikika rebellion file release-contract --revision v1 --reason "…"` to raise a challenge for the team to consider. A delegated rejection represents the team. Use `seikika rebellion show CASE` to inspect the current gate, event head and evidence your account can read. The steward can use `seikika rebellion respond CASE acknowledge --previous HEAD --reason "…"`, investigate the evidence, and record a disposition. The operator skill lists appeal, restoration and verification commands. A local gate hold requires a `gateOwners` grant, a `ruleDigest` from `seikika rebellion digest SCORECARD RULE` and an expiry. When the hold expires, enforcement resumes.

In a running portal open **Standard decisions** or **Challenge standard** on a rule. API clients use `GET /v1/rebellion`, `POST /v1/rebellion` and `GET /v1/rebellion/{case}/history`. MCP clients use `standard_decisions`, `record_standard_decision` and `standard_decision_history`. Reviewers can read evidence within their assignment delegation. [Operator skill and command examples](https://github.com/seikika/seikika/blob/main/plugins/seikika-operator/skills/rebellion/SKILL.md)

## Record an exception for one finding

Use a **waiver** after your team accepts a specific rule failure on one entity. Add an entry under `waivers` with the `entity` ID, `scorecard`, `rule`, `decision`, and `reason`. Use the decision ID as `decision`. Seikika checks for `../docs/decisions/DECISION_ID.md` relative to the manifest directory. For an example, see [Seikika's waivers](https://github.com/seikika/seikika/blob/main/.seikika/waivers.yaml).

Run `seikika validate` and review the report. The rule counts as waived when it fails, and its evidence stays visible. Once the underlying finding is fixed, remove the waiver and check the result with the CI gate.

See [scorecard outcomes](/concepts/scorecards/) for how failures, unknown results, and waivers affect the report.
