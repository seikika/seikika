# Where these answers come from

`tools.json` holds each stand-in tool's credential and its answers by path and query. Names,
titles and addresses were changed to one example component; the field names, types and nesting were not.
Only fields the packages read, and a few beside them, are kept.

| Tool | Source |
| --- | --- |
| SonarQube | Recorded from SonarQube Community Build 26.12 after a scan of a small project, 2026-12-26 |
| Grafana | Recorded from Grafana 13.4.1 with one tagged dashboard and one firing rule, 2026-12-26 |
| Jenkins | Recorded from a Jenkins LTS container after three builds, 2026-12-26. The multibranch project is written by hand, in the form that a folder had in Jenkins 2.346.3 |
| GitHub | Recorded from `api.github.com`, 2026-12-26 |
| GitLab | Recorded from the public API of `gitlab.com`, 2026-12-26 |
| Azure DevOps | The repository and the builds were recorded from a public project on `dev.azure.com`, 2026-12-26. The pull request and the list of pipelines are written by hand from the API's reference |
| PagerDuty | Written by hand. Each request and field is one that [PagerDuty's OpenAPI description](https://github.com/PagerDuty/api-schema) has |
| GitHub's security alerts | Written by hand. Each request and field is one that [GitHub's OpenAPI description](https://github.com/github/rest-api-description) has |
| Datadog | Written by hand, in the same way, from [Datadog's OpenAPI description](https://github.com/DataDog/datadog-api-client-python) |
| Sentry | The example in [Sentry's OpenAPI description](https://github.com/getsentry/sentry-api-schema) |
| Jira | Written by hand from [the reference](https://developer.atlassian.com/cloud/jira/platform/rest/v3/api-group-issue-search/) |
| Tech Insights | Written by hand from the routes and the store of its backend plugin 3.4.0 |
| Tech radar | The sample file of [Backstage's plugin](https://github.com/backstage/community-plugins/tree/main/workspaces/tech-radar) |

The answers to each tool's `probe` request are written by hand from its reference.

PagerDuty, Sentry, Jira, Datadog, Tech Insights and GitHub's security alerts have therefore never answered this connector
themselves. [`experiments/tool-panels`](../../../../experiments/tool-panels/run.sh) checks them, as far as that is
possible without an account.
