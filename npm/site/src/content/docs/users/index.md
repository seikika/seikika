---
title: Use a portal
description: Look up software, check ownership and scores, and build on a portal's catalog.
sidebar:
  order: 1
---

Who owns this service? Why did its score drop? Start with the catalog entry and follow the evidence back to the rule that changed the result.

Ask your operator for the portal URL and sign-in instructions. To try the same investigation with sample data, [explore a portal](/start/portal/).

When a rule flags your software, inspect the evidence. Repair the defect or show the owner a case where the rule gives the wrong advice. [Project charter](/philosophy/)

## Choose a way to read the catalog

| You want to | Use |
|---|---|
| Add, change or find your team's component | [Look after your component](/users/your-component/) |
| Learn how the software fits together | In Seikika's own portal, open the [software guide](/demo/report/#find-your-way-into-the-code) and follow the published records |
| Check a rule’s own tests and evidence | [Review the rule itself](/demo/report/#review-the-rule-itself) |
| Preview a change or follow a request | [Self-service actions](/users/actions/) |
| Browse the catalog as a person | The portal URL in a browser |
| Check an owner, a score, or the evidence behind a rule | The [CLI reference](/start/cli/) |
| Build a script or dashboard | The [HTTP API reference](/users/api/) |
| Connect an agent | [Read the catalog from an agent](/agents/reads/) |
| Run standards checks with an agent in your repository | [Use Seikika in a repository](/agents/repository-workflow/) |
| Request a change the portal offers | [Test and run an action](/users/actions/) |
| Read a change you made in a source repository | [Refresh an entity](/users/refresh/) |

Use the [MCP tool reference](/reference/mcp/) to look up the input fields an agent can send.

## Read an owner or score

For a token-based portal, set `SEIKIKA_URL` in your shell and load `SEIKIKA_TOKEN` from your secret store as your operator directs. Replace `repository:checkout-web` below with your entity's ID. In the local tutorial, use the loopback URL and add `--as bob` to each command.

```bash
seikika owner repository:checkout-web
seikika score repository:checkout-web -o json
seikika explain repository:checkout-web --rule ownership/branch-protected
```

`owner` prints the effective owner and any evidence behind it. `score` prints the levels for one entity. `explain` prints the evidence and fix for one rule. If a rule is hidden, your client may receive a redaction marker. Handle that marker separately from a missing field or a failing rule.

## Build on the results

In the fixture above, Bob can see that an unprotected default branch keeps `checkout-web` at bronze. Take that finding to the repository owner. If another caller receives redacted evidence, ask an authorized reviewer to inspect the rule before recommending a change. [See the fixture result](/connectors/github/example/)

A script can compare a level against your team's minimum and fail a build if the level is too low. Define how the script handles `unknown`, skipped, and redacted results. Use your portal's real level names. The fixture catalog uses levels such as `bronze` and `silver`.

The catalog changes as connectors report new facts and operators update the manifest. Record the snapshot ID if you need to know which catalog version answered a request. Use `min_snapshot` on HTTP endpoints that accept it when your read needs to see a particular update. See the [HTTP API reference](/users/api/#snapshots-and-errors) for response and retry details.
