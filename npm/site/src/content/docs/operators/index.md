---
title: Build a portal
description: Configure standards in Git, check changes with fixtures, and serve a catalog.
sidebar:
  order: 1
---

A developer wants to find the team responsible for a service. An agent needs to know why the service failed a check. As the portal operator, you choose which sources can answer those questions, who can read the answers and where the portal runs.

Pick one standard your team already follows. Agree on how to measure it today and what improvement would be worth making next. [Audit a recent change](/start/quickstart/#audit-your-repository) or read the [project charter](/philosophy/).

## Choose where to start

If reviewers need an exit status on a pull request, start with a CI check. For a report everyone can read at the same point in time, publish a snapshot. Run a shared portal when readers need current data or different permissions.

| Goal | Guide |
|---|---|
| See your own services in a portal on your machine | [See your own services](/start/your-services/) |
| Give your team a portal over its services, with sign-in | [Build a shared portal from catalog files](/operators/catalog-files/) |
| Check one repository and choose its packages | [Quickstart](/start/quickstart/) |
| Score one checkout and catch regressions in CI | [Gate pull requests](/operators/ci/) |
| Learn how a running catalog works | [Explore a portal](/start/portal/) |
| Define catalog data and rules | [Portal manifest reference](/operators/manifest/) |
| Import repositories, tool results, or group membership | [Choose a connector](/connectors/) |
| Understand how a portal works and what a move from Backstage involves | [How Seikika works and how you switch](/operators/how-it-works/) |
| Take over a Backstage catalog | [Move from Backstage to Seikika](/operators/migrate-from-backstage/) |
| Replace a Backstage plugin that you wrote | [Move your own plugins](/operators/move-plugins/) |
| Apply existing checks to a repository or service | [Choose a standards package](/packages/) |
| Review a configuration change | [Change a portal](/operators/portal/) |
| Equip your agent to maintain the portal | [Install the operator plugin](/agents/operator-plugin/) |
| Run a shared service | [Deploy and operate a portal](/operators/deploy/) |
| Diagnose runtime issues | [Monitor and troubleshoot a portal](/operators/observability/) |
| Answer a security review | [Review Seikika's security](/operators/security/) |
| Configure access for people and integrations | [Authentication and authorization](/operators/access/) |
| Define a self-service action | [Define a self-service action](/operators/actions/) |
| Offer actions from several repositories | [Federate repository actions](/operators/federate-actions/) |
| Publish a snapshot with no portal server | [Generate and host a static report](/operators/publish/) |
| Add your organization's logo and color | [Brand a portal or report](/operators/branding/) |
| Track a rollout or update a standard | [Track progress and change a standard](/operators/standards/) |
| Collect a human or agent judgment | [Assess a catalog entity](/operators/assessments/) |

## Keep configuration and tests together

Put `seikika.yaml` in Git. This **manifest** declares which connectors provide data, how to map their records to catalog entities, and which rules to score. Include packages to reuse standards. Keep representative fixtures and tests with the manifest so reviewers can check what a change does before deploying it.

Run `seikika validate` to catch configuration errors, `seikika test` to check fixture expectations, and `seikika plan --local --base` to see how two revisions score the same inputs. Then verify the deployed portal using its readiness endpoint and a sample read. The [release and upgrade guide](/start/versions/) walks through these checks.

For credentials, use [connector secrets](/operators/secrets/). For a custom data source, see [Write a connector](/authors/connectors/).
