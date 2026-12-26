---
"seikika": minor
"backstage": minor
---

A component's page shows what the team's other tools know about it: GitHub, GitLab, Azure DevOps, Jenkins, Argo CD, SonarQube, PagerDuty, Sentry, Jira, Grafana, Datadog and GitHub's security alerts. Include the package for each tool from `packages/tools`. Each one but Datadog's reads the annotation of the tool's Backstage plugin, so catalogs work unchanged. A team's page gathers the open pull requests, alerts, incidents, issues and errors of everything the team owns. The new `http` connector reads any other JSON API from settings, and a manifest's `panels` rule shows the result. The portal also draws a tech radar from the file Backstage's plugin reads, shows decision records and READMEs among the documentation, and draws Mermaid diagrams. Start from `examples/tool-panels`.
