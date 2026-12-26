---
"seikika": minor
"backstage": minor
---

A component's page shows what the team's other tools know about it: GitHub, GitLab, Azure DevOps, Jenkins, Argo CD, SonarQube, PagerDuty, Sentry, Jira and Grafana. Include the package for each tool from `packages/tools`. Each one reads the annotation of the tool's Backstage plugin, so catalogs work unchanged. The new `http` connector reads any other JSON API from settings, and a manifest's `panels` rule shows the result. The portal also draws a tech radar from the file Backstage's plugin reads, shows decision records and READMEs among the documentation, and draws Mermaid diagrams. Start from `examples/tool-panels`.
