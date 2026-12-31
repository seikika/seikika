---
title: Show builds, incidents and code quality
description: Show what GitHub, GitLab, Jenkins, Argo CD, PagerDuty, Datadog, Jira, Sentry, SonarQube and Grafana know about each component, from the annotations your Backstage catalog already has.
availability:
  requires: [connector:http]
---

A component’s page can show what your team’s other tools know about it: its latest builds, open pull requests, who is on call, unresolved errors and code quality. The portal finds the component in each tool by the annotation that the tool’s Backstage plugin reads, so most catalog files can stay as they are. [Check the forms of each annotation](#check-the-annotations) before you switch.

![A component page with panels for GitHub Actions, on-call people, open issues and code quality](/operators/tool-panels.png)

You need a portal whose components have [Backstage annotations](/packages/backstage/), and an account in each tool that can only read.

## Choose the packages

| In Backstage | Package | What a component shows | What is not there |
|---|---|---|---|
| GitHub Actions, GitHub pull requests, GitHub Insights | `github` | Latest runs of any branch and of the default branch, open pull requests, three releases | Logs, re-runs, pull requests that wait for you, contributors, languages and statistics |
| Security Insights | `github-security` | Open Dependabot and code scanning alerts, for the component’s owners. Critical and high ones come first, and at most the newest 100 of each severity group are read | Trends and dismissed alerts |
| GitLab | `gitlab` | Latest pipelines, open merge requests | Issues, releases, coverage, contributors and languages |
| Azure DevOps | `azure-devops` | Latest builds of the repository or of the pipelines you name, active pull requests | Tags and the README |
| Jenkins | `jenkins` | The job’s latest builds. For a folder or multibranch project, the last build of each job in it, those that did not succeed first | Starting a build, jobs in folders below that |
| Argo CD | `argocd` | Applications with health and sync status | Deployment history. [An action can sync](/connectors/argocd/) |
| SonarQube | `sonarqube` | Quality gate, coverage, bugs and four more measures | Ratings from A to E |
| PagerDuty | `pagerduty` | Who is on call now, open incidents | Opening an incident, the change log |
| Datadog | `datadog` | Monitors that are not OK | The embedded dashboard |
| GitHub Pull Requests Board | [The team’s page](#see-what-waits-for-a-team) | Every open pull request of the team | Review and check status, and members’ pull requests in other teams’ repositories |
| Sentry | `sentry` | Unresolved issues of the last 14 days | Charts |
| Jira | `jira` | Open issues of the project, component or label, latest change first. A query of your own shows beside them | The activity stream |
| Grafana | `grafana` | Dashboards by tag, firing alerts | A dashboard inside the page |
| Tech Radar | `tech-radar` | [A radar of its own](#show-a-tech-radar) | |
| Tech Insights | `tech-insights` | [Checks on the facts it collects](#keep-your-tech-insights-checks) | Fact retrievers, which stay in Backstage |
| ADR, README, Mermaid | None | [They show as documentation](/operators/documentation/) | |

Kubernetes has [its own guide](/operators/kubernetes/).

## Connect a tool

This example adds SonarQube. The steps are the same for the others.

1. Create a token in the tool that can only read.
2. Store it in your [secret store](/operators/secrets/) under the name in the table below. To try it, set the variable on the portal server: `sonarqube-token` is `SEIKIKA_SECRET_SONARQUBE_TOKEN`.
3. Include the package in `seikika.yaml`, with the tool’s address. Replace `REVISION` with the full ID of the Seikika commit you reviewed.

```yaml
include:
  - package: github:seikika/seikika/packages/tools/sonarqube@REVISION
    with:
      url: https://sonarqube.example.com
```

4. Run `seikika install`, which fetches the package and pins it in `seikika.lock`. Then run `seikika validate` and restart the portal.
5. Open a component that has the annotation. Its panel shows the project’s quality gate.

| Package | Set under `with` | Secret | What the account needs |
|---|---|---|---|
| `github` | `url` and `web` for Enterprise Server only | `github-token` | Read access to Actions, contents and pull requests. A GitHub App works too |
| `github-security` | `url` for Enterprise Server only | `github-security-token` | Read access to Dependabot alerts and code scanning alerts |
| `gitlab` | `url`, unless it is gitlab.com | `gitlab-token` | The `read_api` scope |
| `azure-devops` | `url`, as `https://dev.azure.com/ORGANIZATION` | `azure-devops-token` | Read access to code and builds |
| `jenkins` | `url` | `jenkins-user`, `jenkins-token` | Read access to jobs |
| `sonarqube` | `url` | `sonarqube-token` | Browse on each project |
| `pagerduty` | `url: https://api.eu.pagerduty.com` in the EU service region, otherwise nothing | `pagerduty-token` | A read-only REST API key |
| `datadog` | `url` and `web`, unless your site is datadoghq.com | `datadog-api-key`, `datadog-application-key` | An application key with the `monitors_read` scope |
| `sentry` | `organization`, and `url` if you host it | `sentry-token` | The `event:read` scope |
| `jira` | `url`. On Data Center also `search: /rest/api/2/search` | `jira-user`, `jira-token` | Browse on each project |
| `grafana` | `url` | `grafana-token` | A service account with the Viewer role |

To sign in another way, set `auth` under `with`. For example, Jira Data Center takes `auth: {bearer: "${secret:jira-token}"}`. [Every way to sign in](/connectors/http/reference/#sign-in)

For Argo CD, declare [its connector](/connectors/argocd/reference/) and include the package without settings.

## Check the annotations

| Annotation | Value |
|---|---|
| `github.com/project-slug` | `owner/repository` |
| `gitlab.com/project-slug` or `gitlab.com/project-id` | The project’s path, or its number |
| `dev.azure.com/project-repo` | `project/repository` |
| `dev.azure.com/project` with `dev.azure.com/build-definition` | A project and the names of its pipelines, with commas between them. The panel then shows those pipelines only |
| `jenkins.io/job-full-name` | One job, folder or multibranch project, with the folders above it, such as `shop/payments`. Several have commas between them |
| `argocd/app-name` | The application’s name |
| `argocd/app-selector` | One label of the applications, as `name=value`. A selector of several terms is not read |
| `sonarqube.org/project-key` | The project’s key |
| `pagerduty.com/service-id` | The service’s ID. `pagerduty.com/integration-key` is not read |
| `datadoghq.com/monitor-tag` | A tag of the monitors, such as `service:payments`. Backstage’s plugin has no such annotation, so add it |
| `sentry.io/project-slug` | The project’s slug, or `organization/project` |
| `jira/project-key` or `jira.com/project-key` | The project’s key. Several have commas between them |
| `jira/component`, `jira.com/components`, `jira/label` | Components or labels that narrow the open issues, with commas between them |
| `jira/all-issues-jql`, `jira.com/jql` | A query in Jira’s own language, for a panel of its own. `{{ project }}`, `{{ component }}`, `{{ label }}` and `{{ team }}` stand for those annotations |
| `grafana/dashboard-selector` | One tag. Expressions with `&&` or `@` are not read |
| `grafana/alert-label-selector` | Labels, as `name=value` with commas between them |

If your catalog names a project in another way, set `select` under `with`. It is an expression that gives the name, or `null` for a component without one:

```yaml
with:
  url: https://sonarqube.example.com
  select: "'sonar' in entity.annotations ? entity.annotations['sonar'] : null"
```

Whoever edits a catalog file writes the Jira query too, so it can show any issue that the portal’s account may see. Set `query: "null"` to leave that panel out.

Set `kinds` if entities other than components should show the panel.

## Read several servers of one tool

Backstage’s plugins put a server’s name in front of a project, such as `eu:shop/payments` for Jenkins. Include the package once for each server. `instance` says which names it reads, and `suffix` keeps the two apart:

```yaml
include:
  - package: github:seikika/seikika/packages/tools/jenkins@REVISION
    with: {url: https://jenkins.example.com, instance: default}
  - package: github:seikika/seikika/packages/tools/jenkins@REVISION
    with:
      url: https://jenkins.eu.example.com
      instance: eu
      suffix: -eu
      heading: ' (Europe)'
      auth: {basic: {user: "${secret:jenkins-eu-user}", password: "${secret:jenkins-eu-token}"}}
```

A component that names no server is on `default`. Without `instance`, the package reads every component and ignores the name.

| Package | Where the server’s name is |
|---|---|
| `jenkins` | `eu:shop/payments` in `jenkins.io/job-full-name` |
| `sonarqube` | `eu/payments` in `sonarqube.org/project-key` |
| `jira` | `eu/PAY` in `jira/project-key` |
| `gitlab` | `gitlab.com/instance` |
| `grafana` | `grafana/host-id` |
| `azure-devops` | `dev.azure.com/host-org`, which includes `dev.azure.com/` |

The other packages have `suffix` and `heading` too. Give each include its own `select`.

## See what waits for a team

Open the page of a group. It gathers the open pull requests, firing alerts, incidents, issues, errors and security alerts of every component the group owns, so that nobody has to open each component. Your own groups are linked from the portal’s home page.

A person sees only the lines of components they may view. The page reads at most 30 projects of each tool and says when the group has more. In a panel that you write yourself, `team: true` adds it to this page.

## Decide who can see a panel

Whoever can view the component sees its panels. The portal reads with its own account and does not ask whether the reader has one in the tool, as Backstage’s plugins do through its proxy. The `github-security` package is the exception: it sets `facet: owner`. Three settings limit this:

- Give the portal’s account access to the projects that every reader of the catalog may know about.
- Set `facet: owner` under `with` to show a panel only to the component’s owners and portal admins. Other people read that it is withheld. The same applies when `select` reads a field with a `facet`, or any field of a `kindExtensions` namespace that has one. This needs [permissions](/operators/access/) in the portal. Without them, everyone who can sign in counts as an owner, so set them up before you include `github-security`.
- Remember that whoever edits a catalog file chooses the project it names. If a tool has projects that must stay private, leave them out of the account’s access.

## Show a tech radar

The `tech-radar` package reads the JSON file that Backstage’s Tech Radar plugin reads. A **Tech radar** link then appears in the portal’s menu.

```yaml
include:
  - package: github:seikika/seikika/packages/tools/tech-radar@REVISION
    with:
      url: https://api.github.com/repos/acme/radar/contents/radar.json
      auth: {bearer: "${secret:github-token}"}
      owner: group:default/platform
```

![A tech radar with four quadrants, and the entries of each listed below it](/operators/tech-radar.png)

`url` can be any address that gives the file. Leave out `auth` if it needs no sign-in. [An example file](https://github.com/seikika/seikika/blob/main/examples/tool-panels/radar.json)

Each entry is a catalog entity of kind `Technology`, with the ring it is in now and the reason. Its page also lists each earlier change. A scorecard can check the radar itself, for example that [every entry on hold says why](/connectors/http/example/).

## Keep your Tech Insights checks

The `tech-insights` package reads the newest facts that your fact retrievers collected, so a scorecard can check them. The retrievers stay in Backstage. Move each one to a connector when you are ready, and change only the rule that reads it.

1. Add a [static token](https://backstage.io/docs/auth/service-to-service-auth/#static-tokens) to the Backstage backend, and store it as the secret `backstage-token`.
2. Include the package. `retrievers` lists the IDs of the fact retrievers.

```yaml
include:
  - package: github:seikika/seikika/packages/tools/tech-insights@REVISION
    with:
      url: https://backstage.example.com/api
      retrievers: entityOwnershipFactRetriever, coverage
      owner: group:default/platform
```

3. Write each check as a rule. This is `{fact: coverage, operator: greaterThanInclusive, value: 70}`:

```yaml
scorecards:
  - name: production-ready
    kind: Component
    owner: group:default/platform
    levels: [bronze]
    rules:
    - name: covered
      level: bronze
      check: entity.techInsights.retrievers.coverage.facts.coverage >= 70
      fix: Add tests until 70% of the lines are covered.
```

| In Tech Insights, `fact` | In a rule, `fact` is `entity.techInsights.retrievers.ID.facts.NAME` |
|---|---|
| `equal`, `notEqual` | `fact == value`, `fact != value` |
| `lessThan`, `greaterThanInclusive` | `fact < value`, `fact >= value` |
| `in`, `notIn` | `fact in ['a', 'b']`, `!(fact in ['a', 'b'])` |
| `contains`, `doesNotContain` | `'a' in fact`, `!('a' in fact)` |
| `all`, `any`, `not` | `&&`, `\|\|`, `!` |

A rule has no clock. To check an age, compare two times in the facts, such as `timestamp(fact) > timestamp(entity.techInsights.retrievers.coverage.timestamp) - duration('720h')`.

A component that a retriever has not seen gets no answer for its check. Seikika can still grant the level when the other rules of that level pass. The package asks once per component on each read, by default once an hour. Set `filter` to ask about fewer.

## Show what components cost

In the Next edition, the `cloud-costs` package adds the page **Cloud costs** to the menu, with the cost of each team and component by month. Like Backstage’s Cost Insights plugin, it has no source of its own: a job of yours writes one JSON file from your cloud bill. The costs are fields of each component, so a scorecard can check them. [The file and the settings](https://github.com/seikika/seikika/blob/main/packages/tools/cloud-costs/README.md)

## List your other tools

In the Next edition, the `links` package adds a page of links to the menu, like the tools page of Backstage’s Explore plugin. You write the links in the manifest:

```yaml
include:
  - package: github:seikika/seikika/packages/tools/links@REVISION
    with:
      title: Tools
      links:
        - {title: Status page, url: "https://status.example.com", about: What customers see, group: Operate}
```

Both packages bring JavaScript that runs in your readers’ browsers. [Review it](/authors/portal-components/#what-a-component-can-and-cannot-do) before you install them. For a page that no package has, [write your own](/authors/portal-components/#add-a-page).

## Tell everyone something

In place of Backstage’s Announcements plugin, a portal administrator [writes an announcement](/operators/notifications/#announce-something-to-everyone) in the portal. Everyone sees it as a banner until they dismiss it.

## When a panel shows no data

| The panel says | What to do |
|---|---|
| Nothing: it is not there | The component lacks the annotation, or its kind is not in `kinds`. |
| The tool has nothing by this name | Compare the annotation with the tool. Some tools give the same answer for a project that the account may not see. |
| The `url` does not seem to lead to the tool | Correct `url` under `with` or in the connector’s settings. |
| The tool could not be reached | Check `url`, and that the portal’s network allows it. |
| HTTP 401 or 403 | The secret is wrong, has expired, or lacks a permission in the table above. |
| The connector is not running | Usually a secret is not set. **Operations** says why. If it says `unknown field`, the package is newer than your Seikika: update Seikika, or include the package at your Seikika’s release. |
| Too many reads are running now | Eight reads run at once on each instance, and at most four for one person. Try again. |

A panel says “nothing to show” only after the tool has answered. An administrator also finds failed reads under **Operations**.

Agents get the same lines and reasons from the `panels` tool of the portal’s [MCP server](/users/api/).

## Know the limits

- A stored panel reads up to 5,000 records of an entity and says when there are more.
- A panel is read when someone opens the page, and its answer is repeated for one minute. **Refresh** reads again. The portal stores none of it, so search and scorecards do not include it.
- Whoever edits a component’s catalog file chooses the key that the panel shows, and the portal reads it with its own account. Give that account access only to what everyone who can open the portal may see.
- `seikika report` pages have no panels, because they are files without a portal’s permissions.
- For a tool that is not in the list, [write the settings yourself](/connectors/http/reference/). It needs a JSON API that answers `GET` requests.

:::caution
The packages for GitHub, GitLab, SonarQube, Grafana and Jenkins were tested against real servers. Sentry’s showed errors from GlitchTip, a separate product that copies Sentry’s API, and Azure DevOps’s read a public project that had no open pull requests. PagerDuty’s, Jira’s, Datadog’s and the one for GitHub’s security alerts have only read stand-ins. Their requests were checked against each vendor’s published API description, and Jira’s against a widely used client. Compare the first answer with the tool before you rely on it.
:::

[How panels work](https://github.com/seikika/seikika/blob/main/docs/design/tool-panels.md) · [Example portal](https://github.com/seikika/seikika/tree/main/examples/tool-panels)
