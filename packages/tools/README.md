# Tool packages

Each package here shows what one tool knows about a component on the component's page. It finds the component in the tool by the annotation that the tool's Backstage plugin reads. Datadog's plugin has none for this, so that package has its own. [Set them up](https://seikika.com/next/operators/tool-panels/)

| Package | Shows | Annotation |
| --- | --- | --- |
| [`argocd`](argocd/README.md) | Applications with health and sync status, from a connector you declare | `argocd/app-name` or `argocd/app-selector` |
| [`azure-devops`](azure-devops/README.md) | Builds and active pull requests | `dev.azure.com/project-repo`, `dev.azure.com/build-definition` |
| [`cloud-costs`](cloud-costs/README.md) | What each component costs, from a file that your job writes, with a page for all teams | None |
| [`datadog`](datadog/README.md) | Monitors that are not OK | `datadoghq.com/monitor-tag` |
| [`github`](github/README.md) | Actions runs, also of the default branch, open pull requests and releases | `github.com/project-slug` |
| [`github-security`](github-security/README.md) | Open Dependabot and code scanning alerts, to the owners | `github.com/project-slug` |
| [`gitlab`](gitlab/README.md) | Pipelines and open merge requests | `gitlab.com/project-slug` or `gitlab.com/project-id` |
| [`grafana`](grafana/README.md) | Dashboards and firing alerts | `grafana/dashboard-selector`, `grafana/alert-label-selector` |
| [`jenkins`](jenkins/README.md) | Builds of a job, or the last build of each job in a folder | `jenkins.io/job-full-name` |
| [`jira`](jira/README.md) | Open issues, and those of a query | `jira/project-key`, `jira/component`, `jira/label`, `jira/all-issues-jql` |
| [`links`](links/README.md) | A page of links from settings, for tools that the catalog does not hold | None |
| [`pagerduty`](pagerduty/README.md) | Who is on call, and open incidents | `pagerduty.com/service-id` |
| [`sentry`](sentry/README.md) | Unresolved issues | `sentry.io/project-slug` |
| [`sonarqube`](sonarqube/README.md) | Quality gate and measures | `sonarqube.org/project-key` |
| [`tech-insights`](tech-insights/README.md) | The facts of Backstage's Tech Insights, for a scorecard to check | None |
| [`tech-radar`](tech-radar/README.md) | A tech radar, from the JSON file that Backstage's plugin reads | None |

These packages hold settings, and two hold a page. They hold no standards, so they have no scorecards. Each has a `tests/` portal that loads it on its own, and is scored against [the package contract](../../docs/design/package-contract-charter.md). [`examples/tool-panels`](../../examples/tool-panels/README.md) includes all but `cloud-costs` and `links`, which are in [`examples/portal-pages`](../../examples/portal-pages/README.md), and `scripts/tool-panels-acceptance.sh` checks what each one asks its tool and shows.

To add a tool, copy the package that is closest to it, with its README and `tests/`. Set `probe` to a request that the tool always answers. Then add the tool's answers to [the stand-in](../../crates/seikika-connector-http/tests/fixtures/README.md) and a line to the script. State where the answers come from.
