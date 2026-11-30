---
title: Audit CI across a GitLab group
description: Score private projects before any team installs Seikika, share a static report, and check a proposed fix against the same standard.
tool: GitLab CI Lint
fixtureReport: true
evidence:
  label: Passing GitLab CE acceptance run
  url: https://github.com/seikika/seikika/actions/runs/46451450755/job/141962795693
---

A group administrator wants to know which teams can run a pipeline. The platform team puts one standard in its portal. GitLab lists the active projects the operator can read, including projects in nested subgroups. For each default branch, Seikika records the commit SHA and asks GitLab to validate its CI configuration. A project needs no Seikika files to appear in the report.

## What happened on a real group

On November 30, 2026, the acceptance run created three private projects on GitLab CE 19.6.1. The clean project included a second YAML file. A subgroup project had `script: 42`. The third project had no commits. A Developer-level group token with `read_api` scored all three before any project installed Seikika.

| Evidence | Clean project | Broken project | Empty project |
| --- | --- | --- | --- |
| First group report | Pass | Fail | Unknown |
| Owner previews `script: echo checked` | | Proposed pass, central fail | |
| Group report after commit | Pass | Pass | Unknown |
| Served portal after commit | Pass | Pass | Unknown |

GitLab’s diagnostic identified the invalid script type. The repaired project kept the same project ID and acquired a new commit SHA. The CI workflow runs this scenario in its `gitlab-acceptance` job. Its `gitlab-example-reports` artifact contains the initial scores, the proposal alongside the central verdict, and the final static and served reports. [Passing acceptance run](https://github.com/seikika/seikika/actions/runs/46451450755/job/141962795693) · [Download that run’s reports](https://github.com/seikika/seikika/actions/runs/46451450755/artifacts/15395230123) · [Inspect the separate local GitLab CE run’s revisions and rule results](https://github.com/seikika/seikika/blob/main/examples/gitlab-fleet-ci/verified.json)

## Try the report on your laptop

From a [source checkout with the CLI built](https://seikika.com/start/install/), run these commands at the repository root. The replay uses three example projects and needs no GitLab account.

```sh
export PATH="$PWD/target/debug:$PATH"
example=examples/gitlab-fleet-ci
seikika validate "$example"
seikika test "$example"
seikika report "$example" --fixtures -o web --out /tmp/fleet-ci
```

Open `/tmp/fleet-ci/index.html` and choose **Scorecards → GitLab CI configuration**. The static directory can be shared with a colleague. Its `report.json` also contains the full rule results under `scores.ci-config`.

| Fixture project | Rule result | Operator’s next action |
| --- | --- | --- |
| acme/clean (101) | Pass | Count the project toward the campaign target. |
| acme/platform/broken (102) | Fail | Change the numeric job script to a command string. |
| acme/restricted (103) | Unknown | Check the operator’s access to the default branch and rerun the audit. |

One of three projects meets the target. Failure and unknown can both have level `none`. Inspect the rule verdict before asking an owner to change a pipeline.

In a recorded handoff, one fresh agent read the exported scorecard, classified all three projects correctly, and returned the specified repair for project 102. The trial tested interpretation of this fixture and a prescribed change. [Read the prompt, response and grading results](https://github.com/seikika/seikika/tree/main/experiments/gitlab-fleet-ci)

## Audit your group

Build `seikika-cli` and `seikika-connector-gitlab` from the same revision. Export `GITLAB_URL` (for example, `https://gitlab.com`), `GITLAB_GROUP` (the full group path), and `GITLAB_TOKEN` from your secret store. Use a group token with the `read_api` scope and access to project code, or a personal access token with equivalent permissions. The manifest enables `ciLint: true` on the GitLab connector.

```sh
seikika report "$example" -o web --out /tmp/my-group-ci
```

Compare the project count with the group inventory for that credential. Archived projects and projects shared in from other groups are outside the audit. An invisible project cannot contribute to the denominator. A lint or branch read error leaves a visible project unknown. Share a private group’s report only with authorized readers. Diagnostics and project names travel with the static files.

## Rehearse a fix before merging

From a project working copy, pass its numeric GitLab project ID, edited root CI file and an output directory to the example’s preview command. Use the same source revision of the example as your operator. With `seikika` on PATH and your GitLab URL and a project credential exported, run:

```sh
python3 /path/to/seikika/examples/gitlab-fleet-ci/preview.py 102 .gitlab-ci.yml --out /tmp/proposed-ci
```

For this write-method API, use a project or personal access token with the `api` scope and permission to create pipelines. The preview sends your edited file to that project’s CI Lint endpoint. GitLab resolves local includes from the remote default branch. To check changes spanning several files, commit the candidate tree to a branch and use `GET /projects/:id/ci/lint?content_ref=<commit-sha>`. The preview scores the result with the operator’s `standard.yaml`. The preview exits zero when the project meets the shared campaign target. The group’s score still describes the recorded commit until the team merges and the operator audits again. Teams can adopt this preview independently, including in repository CI.

### Compare the proposal with the group score

An operator can stage an adopting team’s report alongside the fleet inventory. Copy `/tmp/proposed-ci/report.json` to `proposal.json` in the operator manifest directory and add the following to its `seikika.yaml`. Replace 102 with the project ID. Rerun the group report.

```yaml
federation:
  reportSources:
    proposed: {title: Project working copy, path: proposal.json, public: true}
  catalogAliases:
    - {source: [proposed], kind: Project, from: 'project:102', to: 'project:102'}
```

Open the project in the catalog to compare the committed revision with the proposed score. The campaign still counts the central verdict once per project. Stage each additional adopter’s report under its own source name. Use `public: true` only for a publication cleared for everyone who can read the report. For an operator-only publication on a served portal, use `public: false`; static exports omit that source. Control access to the exported directory itself.

## Serve the same standard

Run `seikika serve "$example" --listen 127.0.0.1:8080` with the connector installed and the same group settings. Open [the local report](http://127.0.0.1:8080/report/?as=operator). If the initial inventory read fails, the freshness timer has no successful read to refresh. Check the connector error, rerun the local group report to confirm access, then restart the portal to request a fresh inventory. For an organization deployment, configure storage, authentication and reader permissions before exposing the portal. [Deploy and operate a portal](https://seikika.com/operators/deploy/)

The group listing establishes the project inventory. A branch read pins each lint request to the commit under review. GitLab resolves the pipeline configuration, so the operator avoids cloning every repository. Static lint checks pipeline definition validity. Job execution, runner availability, security findings and unpinned external includes need other evidence. For GitHub Actions, the [GitHub organization example](https://github.com/seikika/seikika/tree/main/examples/github-org-federation) reads immutable workflow blobs and uses zizmor offline. [GitLab Groups API](https://docs.gitlab.com/api/groups/#list-projects) · [GitLab CI Lint API](https://docs.gitlab.com/api/lint/)

[Compare fact sources and operating limits](https://github.com/seikika/seikika/blob/main/examples/gitlab-fleet-ci/sources.md)
