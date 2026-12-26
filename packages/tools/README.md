# Tool packages

Each package here shows what one tool knows about a component on the component's page. It finds the component in the tool by the annotation that the tool's Backstage plugin reads. [Set them up](https://seikika.com/next/operators/tool-panels/)

| Package | Shows | Annotation |
| --- | --- | --- |
| [`argocd`](argocd/seikika-package.yaml) | Applications with health and sync status, from a connector you declare | `argocd/app-name` |
| [`azure-devops`](azure-devops/seikika-package.yaml) | Builds and active pull requests | `dev.azure.com/project-repo` |
| [`github`](github/seikika-package.yaml) | Actions runs, open pull requests and releases | `github.com/project-slug` |
| [`gitlab`](gitlab/seikika-package.yaml) | Pipelines and open merge requests | `gitlab.com/project-slug` or `gitlab.com/project-id` |
| [`grafana`](grafana/seikika-package.yaml) | Dashboards and firing alerts | `grafana/dashboard-selector`, `grafana/alert-label-selector` |
| [`jenkins`](jenkins/seikika-package.yaml) | Builds of a job | `jenkins.io/job-full-name` |
| [`jira`](jira/seikika-package.yaml) | Open issues | `jira/project-key` |
| [`pagerduty`](pagerduty/seikika-package.yaml) | Who is on call, and open incidents | `pagerduty.com/service-id` |
| [`sentry`](sentry/seikika-package.yaml) | Unresolved issues | `sentry.io/project-slug` |
| [`sonarqube`](sonarqube/seikika-package.yaml) | Quality gate and measures | `sonarqube.org/project-key` |
| [`tech-radar`](tech-radar/seikika-package.yaml) | A tech radar, from the JSON file that Backstage's plugin reads | None |

These packages hold settings and no standards, so they have no scorecards and no test portal of their own. [`examples/tool-panels`](../../examples/tool-panels/README.md) includes all of them, and `scripts/tool-panels-acceptance.sh` checks what each one asks its tool and shows.

To add a tool, copy the package that is closest to it. Then add the tool's answers to [the stand-in](../../crates/seikika-connector-http/tests/fixtures/README.md) and a line to the script. State where the answers come from.
