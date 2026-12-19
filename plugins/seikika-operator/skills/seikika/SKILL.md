---
name: seikika
description: Guides Seikika portal operators. Use when adopting Seikika, authoring standards, assessing evidence, investigating a score or operating a portal.
---
# Work on a Seikika portal

1. Identify the target checkout, portal and intended outcome. Read local instructions and use the same CLI, packages and connectors as CI.
2. Load the matching guide below. Follow a second guide only when the task crosses that boundary.
3. Check the result against the original request. Report the evidence, any skipped checks and the decision that remains with the operator.

- To start a portal or design a scorecard, rule or rubric, read [Build standards](references/build.md).
- For a stale review, an unexpected score or a challenge, read [Review evidence](references/review.md).
- For a live portal or a requested action preview, use the operating procedure below.

Discover commands and flags from the installed version. For example, from a checkout with a portal at `.seikika`:

```sh
seikika --help
seikika validate .seikika
```

Do not publish, approve, execute a change or relax a standard without authorization. A successful preview or fixture test grants no authority. Preserve unknowns when evidence is missing.

## Inspect before acting

Confirm the portal, identity and permitted scope. Use read-only tools for investigation. Check `seikika run --help` for local actions and the connected server's advertised tools for a live portal.

For a requested preview, verify the target and inputs. Report the affected resources, proposed changes, required approvals and postcondition. Stop at the preview. Do not expose confirmation tokens or secrets. A request to inspect an action does not authorize dispatch.

Only carry out an authorized action through its documented approval path. Verify the effect from a fresh observation before claiming success. Report a blocked or uncertain result as such.
