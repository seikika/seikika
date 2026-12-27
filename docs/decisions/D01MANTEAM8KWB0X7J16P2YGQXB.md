---
id: D01MANTEAM8KWB0X7J16P2YGQXB
decided: 2026-12-25T05:23:09Z
---

# The GitHub connector creates a repository from a versioned template

## Context and Problem Statement

This is about a tool: the `github` connector gains one action. It builds story S8 of
[federated-actions.md](../design/federated-actions.md) on the action commands of
[D01M93WWPNRQ4ZACJ7HX61CPY54](D01M93WWPNRQ4ZACJ7HX61CPY54.md). It was made in a coding session and
awaits the owner's review in the pull request.

**Problem.** Backstage's software templates create a repository and register it in the catalog.
Seikika had previews, approvals and verification, but nothing that created a repository.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Who picks the template? | The operator, in the connector's `templates` setting, keyed by action name. A requester supplies values only |
| What is the version? | The configured `ref`. A preview resolves it to a commit, the confirmation covers that commit, and the run creates from it. If the ref moves while a request waits for approval, the run ends `preview_stale` |
| How are values filled in? | `${{ values.<input> }}` in contents and paths, as in a Backstage skeleton. A filter or other expression over `values` blocks the preview. Every other `${{ … }}` is copied, so GitHub Actions workflows need no escaping |
| How does the catalog know the version? | The new repository holds `.seikika-template.json` with the template, commit and values. The connector reads it back as `generated-repository` |
| What does the action target? | The template, which is a catalog entity (`repository-template`). The postcondition is that the template lists the new repository at the confirmed commit |
| What if a step fails after the repository exists? | The run fails and names the repository. The connector does not delete it |

## Considered Options

**Alternatives.**

| Option | Why not |
|---|---|
| GitHub's `generate` endpoint for template repositories | It copies the default branch as it is: no values and no choice of version |
| A `github-workflow` executor around cookiecutter or copier | It works today, but its preview cannot show the files, and each operator writes and secures the workflow |
| A template engine with conditions and filters | More of Backstage's syntax, and a new dependency. Reopen when a real template needs it |

## Consequences

**Limits.** GitHub only. A template holds at most 200 files and 5 MiB. The marker is a claim: anyone
who can push to the repository can edit it. Story S9, updating a repository to a newer template, is
not built.

## Confirmation

**Evidence.** The [create-service example](../../examples/create-service/README.md) runs the request,
approval, creation and catalog entry in `mise run acceptance:create-service`. The
[trial record](../research-log/2026-12-25-create-a-repository-from-a-template-against-emulate.md)
lists the results. They come from Emulate, not github.com.

**Owner and reopening.** The connector maintainers own this. Reopen it when a real template needs
conditions or filters, when a template passes the size limits, or when a trial on github.com
contradicts the recorded behavior.
