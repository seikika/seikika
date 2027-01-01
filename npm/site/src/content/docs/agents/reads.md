---
title: Read the catalog from an agent
description: Connect an MCP client, discover its tools, and read a scorecard with the caller's permissions.
sidebar:
  order: 3
---

Give your agent a question you can check yourself. Which rule held a repository below its next level? Connect the agent to a running portal through Model Context Protocol (MCP). You can use [the practice portal](/start/portal/) or ask your operator for the shared portal URL and credentials.

Ask the agent to show you the evidence behind the score before proposing a fix. If following the advice would break the software, take the owner an example they can reproduce. [Seikika project charter](/philosophy/)

## Connect a client

Use the client settings for a Streamable HTTP server. Set the URL to the portal's `/mcp` endpoint. A token-based portal expects `Authorization: Bearer …`. Use your client's secret store for the token. For local fixture use, set `x-seikika-user` to the fixture name, such as `bob`.

If your client uses standard input and output (stdio), configure it to run the CLI as a subprocess. For the loopback example, use this command and arguments:

```bash
seikika mcp --url http://127.0.0.1:8080 --as bob
```

For a token-based portal, load `SEIKIKA_TOKEN` into the subprocess environment and set `--url` to the shared portal's HTTPS root. The CLI connects to `/mcp` for you.

## Discover the tools and read a score

Ask your client to list tools. It should show names such as `get`, `owner_of`, `scorecard_status`, and `explain`. Look up their input fields and CLI equivalents in the [MCP tool reference](/reference/mcp/).

For example, a developer asks why `checkout-web` falls short of silver. Discover the tools first so the agent can distinguish a visible score from the evidence this caller may inspect.

Call `scorecard_status` with the following arguments on the fixture portal:

```json
{
  "id": "repository:checkout-web",
  "scorecard": "ownership"
}
```

Look for a bronze ownership level. As Bob, you can use `explain` with `id` set to `repository:checkout-web` and `rule` set to `ownership/branch-protected` to see why the next level failed. The portal applies the same permissions to MCP and HTTP reads. A response can show the level and redact rule details.

## When an assigned standard conflicts with the work

An adoption request gives you a reason to test the requirement against its intended outcome. You can raise a concern even when the rule passes. For example, a rule may reward removing a manifest that the package manager needs. Try the consumer operation in a disposable checkout and save enough evidence for the author to reproduce it.

1. Call `standard_decisions` with `{}`. Find the assignment, revision, existing cases and actions available to your authenticated account. If the assignment or grant is missing, take the counterexample to the operator who owns the local delegation policy.
2. If the rule serves its purpose, adopt it and verify the result. If more time would solve the problem, track the blocker and next milestone. If the requirement itself is defective here, use `challenge` to raise the issue or, with the adopter's delegation, `reject` to declare the team's position.
3. Read an existing case with `standard_decision_history` using its `caseId`. Write an authorized action with `record_standard_decision`. An opening event needs the exact assignment and revision, a new case ID, a stable event ID, the action and a concrete reason. Later events use the current head as `previous`. Retry the same event with its original ID and predecessor. After a conflicting write, read the case again before choosing a new action.

Rejection leaves the raw rule result visible. Read `effectiveGate` on the current target to see whether enforcement continues. The [operator walkthrough](/operators/standards/#hear-a-challenge-to-the-rule) follows the case through review and adopter verification. The [research behind the process](/philosophy/dissent/) explains why the author needs to hear the objection even when only one team encounters the defect.

## Refresh data or run an action

If you need a newer source value, ask the portal to [refresh one entity](/users/refresh/). For writes, use `list_actions` and `preview_action` to see what the portal offers and review the effects. `run_action` requires the preview token. Use `get_run` to check the result. Pass approval requests to an eligible person. See [Test and run an action](/users/actions/).
