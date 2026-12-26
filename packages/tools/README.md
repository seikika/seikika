# Tool packages

Each package here shows what one tool knows about a component on the component's page. It finds the component in the tool by the annotation that the tool's Backstage plugin reads. Datadog's plugin has none for this, so that package has its own. [Set them up](https://seikika.com/next/operators/tool-panels/)

| Package | Shows | Annotation |
| --- | --- | --- |
| [`argocd`](argocd/README.md) | Applications with health and sync status, from a connector you declare | `argocd/app-name` |
| [`azure-devops`](azure-devops/README.md) | Builds and active pull requests | `dev.azure.com/project-repo` |
| [`datadog`](datadog/README.md) | Monitors that are not OK | `datadoghq.com/monitor-tag` |
| [`github`](github/README.md) | Actions runs, open pull requests and releases | `github.com/project-slug` |
| [`github-security`](github-security/README.md) | Open Dependabot and code scanning alerts, to the owners | `github.com/project-slug` |
| [`gitlab`](gitlab/README.md) | Pipelines and open merge requests | `gitlab.com/project-slug` or `gitlab.com/project-id` |
| [`grafana`](grafana/README.md) | Dashboards and firing alerts | `grafana/dashboard-selector`, `grafana/alert-label-selector` |
| [`jenkins`](jenkins/README.md) | Builds of a job, or the last build of each job in a folder | `jenkins.io/job-full-name` |
| [`jira`](jira/README.md) | Open issues | `jira/project-key` |
| [`pagerduty`](pagerduty/README.md) | Who is on call, and open incidents | `pagerduty.com/service-id` |
| [`sentry`](sentry/README.md) | Unresolved issues | `sentry.io/project-slug` |
| [`sonarqube`](sonarqube/README.md) | Quality gate and measures | `sonarqube.org/project-key` |
| [`tech-radar`](tech-radar/README.md) | A tech radar, from the JSON file that Backstage's plugin reads | None |

These packages hold settings and no standards, so they have no scorecards. Each has a `tests/` portal that loads it on its own, and is scored against [the package contract](../../docs/design/package-contract-charter.md). [`examples/tool-panels`](../../examples/tool-panels/README.md) includes all of them, and `scripts/tool-panels-acceptance.sh` checks what each one asks its tool and shows.

To add a tool, copy the package that is closest to it, with its README and `tests/`. Then add the tool's answers to [the stand-in](../../crates/seikika-connector-http/tests/fixtures/README.md) and a line to the script. State where the answers come from.
