---
date: 2026-12-26
---

# Tool packages checked against software nobody here wrote

**Result.** Seikika now covers what 24 of the 32 most downloaded plugins show, most of them in part. It covered 21
[in the first log](2026-12-26-which-backstage-plugins-teams-install-and-the-tools-behind-them.md). The new ones are
the pull request board, Datadog and security insights. PagerDuty, Jira, Datadog and GitHub's security alerts have
still never answered the portal themselves.

## How, without accounts

`experiments/tool-panels/run.sh` repeats these. It needs Docker and a network, so CI does not run it.

| Tool | Checked against | Result |
|---|---|---|
| Sentry | GlitchTip, a separate product that copies Sentry's API, in a container. Sentry's own Python SDK sent three errors to it | The unchanged package showed them as one issue |
| Azure DevOps | `dev.azure.com/dnceng-public/public`, which needs no account | All three requests were answered. The project had no build or open pull request to show |
| Jira | `jira.js` 6.6.0, a client that others maintain | It sends the search that the package sends, and reads the stand-in's answer |
| PagerDuty, Sentry, Azure DevOps, Datadog, GitHub's security alerts | Each vendor's OpenAPI description, at a pinned commit | Every path, parameter and field that the packages use is described, with its type |

A description shows that a request is allowed and that a field exists. It does not show what an account with real
data answers, how a permission that is missing looks, or where a rate limit begins.

The descriptions are downloaded and not kept: PagerDuty's repository has no license, and Sentry's has one that
is not open source. GitHub's is MIT and Datadog's is Apache-2.0.

## What it corrected

- The PagerDuty package read `user.name`, which only an extra parameter adds and the description of on-call
  entries does not promise. It now reads `summary`.
- GlitchTip takes only a project's number where Sentry takes its number or slug.
- Datadog has no public server that can be asked. Backstage's plugin embeds a dashboard by its address, which says
  nothing about monitors, so the package has an annotation of its own.
- This repository's own security alerts could not be used as a recording: the session's token may not read them.

## Tried in a browser

A group's page with nine panels from the stand-ins, the form for an announcement, and its banner. On a catalog
that came from Backstage, the home page's list of a team's entities was empty before, because those entities
have an `owner` and no `ownership`. It is filled now.

## Sources

- [PagerDuty](https://github.com/PagerDuty/api-schema), [Sentry](https://github.com/getsentry/sentry-api-schema),
  [Azure DevOps](https://github.com/MicrosoftDocs/vsts-rest-api-specs),
  [GitHub](https://github.com/github/rest-api-description) and
  [Datadog](https://github.com/DataDog/datadog-api-client-python). `experiments/tool-panels/contracts.py` has the commits.
- [GlitchTip](https://glitchtip.com/documentation/) and [jira.js](https://github.com/MrRefactoring/jira.js).
