---
date: 2026-12-26
---

# Which Backstage plugins teams install, and the tools behind them

**Result.** Seikika now covers what 21 of the 32 most downloaded plugins that are not part of Backstage show,
most of them in part. It covered five before. Ten tools answer on a component's page from the annotations that the
plugins read. Real servers answered for GitHub, GitLab, SonarQube, Grafana and Jenkins. PagerDuty, Sentry and
Jira have only answered through stand-ins made from their published references.

## Which plugins

The npm registry's search gives downloads for the last 30 days. On 2026-12-26, 38 queries (`backstage-plugin`,
the publishers' scopes and tool names) found 1,596 packages. The table has each plugin's frontend package, since
a team that uses the plugin installs it. Libraries, backends and command-line validators are left out, and so are
Spotify's paid plugins other than Soundcheck.

Downloads count every CI run, so they rank plugins and do not count teams. A package that another package
depends on ranks higher than its use.

| Plugin | Downloads | In Seikika now |
|---|---|---|
| TechDocs Mermaid add-on | 265,792 | **New.** Diagrams drawn in a sandboxed frame |
| GitHub Actions | 228,542 | **New.** Runs, without logs or a re-run button |
| Argo CD (Roadie) | 156,104 | **New.** On the component's page. The connector and its sync action existed |
| Tech Radar | 155,219 | **New.** Reads the same file |
| ADR | 124,440 | **New.** Decision records among the documents |
| GitHub Insights | 120,569 | **New, in part.** Releases and the README. No contributors, languages or statistics |
| GraphiQL | 96,938 | No |
| SonarQube | 90,359 | **New.** Gate and seven measures |
| Announcements | 83,232 | In part. A notification to `everyone`. No page to write one, and no banner |
| RBAC | 80,308 | Already, as an authorization model in a file. No page to edit roles |
| GitHub pull requests | 75,620 | **New.** Open ones, without statistics |
| README | 73,170 | **New.** Among the documents |
| Tech Insights | 69,116 | Already. Scorecards |
| Soundcheck | 69,078 | Already. Scorecards, tracks and campaigns |
| GitLab | 64,884 | **New.** Pipelines and merge requests, without languages or contributors |
| Explore | 59,463 | No |
| Pull request board | 45,585 | No. Each component lists its own |
| PagerDuty | 41,746 | **New.** On call and incidents, without opening an incident |
| Grafana | 41,291 | **New.** Dashboards by tag and firing alerts, without an embedded dashboard |
| Shortcuts | 40,437 | No |
| Jira | 36,307 | **New.** Open issues, without the activity stream |
| Jenkins | 36,240 | **New.** Builds, without a rebuild button |
| Azure DevOps | 34,039 | **New.** Builds and pull requests, without tags or the README |
| Q&A | 34,074 | No |
| Entity feedback | 31,860 | No |
| Confluence search | 31,099 | No |
| Datadog | 26,251 | No. It embeds a public dashboard, which a link does as well |
| Todo | 24,261 | No |
| Cost insights | 24,069 | No |
| Sentry | 23,042 | **New.** Unresolved issues |
| Security insights | 22,571 | No |
| Linguist | 20,957 | Already, from files on disk through the `languages` package |

Badges, at 22,221 downloads, is a small image endpoint that no portal page shows, so it is not in the table.

## How the tools were read without accounts

| Tool | What answered |
|---|---|
| SonarQube Community Build 26.12, Grafana 13.4.1, Jenkins LTS | Containers in this session. A project was scanned, a rule was made to fire, and three builds ran. The portal read all three |
| GitHub, GitLab | Their public APIs, about public projects. The portal read both |
| Backstage's sample radar | The portal read the file from GitHub |
| Azure DevOps | The public API answered `curl` for a public project's repository, builds and pull requests. The portal itself has read only a disabled repository there |
| Argo CD | The connector's own stand-in. The connector was tested against a real Argo CD 2.6.15 earlier |
| PagerDuty, Sentry | A stand-in with the examples of their OpenAPI descriptions |
| Jira | A stand-in written by hand from Atlassian's reference |

The answers became the stand-in in `crates/seikika-connector-http/tests`, and its
[README](../../crates/seikika-connector-http/tests/fixtures/README.md) gives the source of each.
`scripts/tool-panels-acceptance.sh` passed against it.

## What the real servers corrected

- Jenkins gives a time as milliseconds and a job in a folder as `/job/a/job/b`. A panel's `at` now takes a
  number, and `slash` says what a `/` in a key becomes.
- Sentry's description marks the endpoint for one project's issues as deprecated. The package uses the
  organization's, which needs the organization's name as a setting.
- SonarQube gives no analysis date with the measures. The package reads it in a second request, and a server that
  refuses that request still shows the rest.
- A secret that is not set leaves `auth: {}`. The connector takes that for a missing credential, so a tool that needs
  none says `none: true`.

## Not proven

- Any answer from a real PagerDuty, Sentry or Jira account, or from Jira Data Center.
- GitHub Enterprise Server, a self-managed GitLab, and a private Azure DevOps organization.
- Rate limits at the size of a large organization. The design keeps an answer for a minute, which bounds the
  requests for one component and not for a thousand.

## Sources

- [npm registry search](https://registry.npmjs.org/-/v1/search?text=backstage-plugin), read 2026-12-26.
- Annotations: the source of each plugin's released package, read from npm on 2026-12-26. `jenkins.io/job-full-name`
  is from the [Jenkins backend's README](https://github.com/backstage/community-plugins/blob/main/workspaces/jenkins/plugins/jenkins-backend/README.md),
  which also allows a list of jobs and an instance's name in front. The package reads neither.
- [PagerDuty's OpenAPI description](https://github.com/PagerDuty/api-schema) and
  [Sentry's](https://github.com/getsentry/sentry-api-schema).
- [Jira's issue search reference](https://developer.atlassian.com/cloud/jira/platform/rest/v3/api-group-issue-search/).
