---
id: D01MATXQKD684S66DM0E1H571AW
decided: 2026-12-27T05:00:00Z
---

# Backstage templates can publish to GitLab, Gitea, Argo CD and Kubernetes

## Context and Problem Statement

[D01MATG6XBJJGQCJ3Y4W6Y1CK6H](./D01MATG6XBJJGQCJ3Y4W6Y1CK6H.md) was to be reopened when
publishing to GitLab is asked for. Of 402 public templates kept back for the first score, 179 needed something
unsupported. GitLab, Argo CD and Gitea blocked the most of them, with password fields and Kubernetes after that.

## Considered Options

Mapping each step to a workflow or a pipeline already works, and stays for every other
action. It makes the operator write what Backstage's actions do, and its preview cannot say what will change.
Running the community's action plugins needs Node and gives each plugin the connector's access. Argo CD and
Kubernetes connectors that carry out steps for another connector would need calls between connectors, which
do not exist.

## Decision Outcome

**The GitHub and the GitLab connector run templates with one shared crate. An operator names each further
place that templates may change, and the actions for it are written here rather than handed to a workflow.**
Owner: the maintainers. About the box: a template is a tool that a team already has, and it still works in
Backstage.

| Question | Answer |
|---|---|
| Where does the code live? | `seikika-templates`. A connector supplies its source host through the `Host` trait, so a template previews and runs the same way from GitHub and from GitLab |
| Whose access? | Each place has its own entry in the connector's settings, with its own token. A template cannot name an address or a token |
| What limits a template? | A GitLab group, a Gitea organization, the namespaces of a cluster. More needs the template's `owners` |
| What if it exists already? | A repository stops the preview. An Argo CD application with the same settings stays, and one with other settings stops the preview |
| How is a Kubernetes manifest checked? | By the cluster: server-side apply as a dry run in the preview. Seikika takes over the fields of `kubectl apply`, so a field that leaves the manifest leaves the object |
| What of a password field? | The operator sets one value for the template. An answer would be stored with the run and shown to its approvers |
| What if an answer is lost? | The run stops and lists the change as one that may have been made. Repeating it could make it twice |

## Consequences

These are not done: Azure DevOps, Bitbucket, Harness and Ansible actions, and `fetch:cookiecutter`, which needs
Python. Each blocks few of the public templates.

## Confirmation

`scripts/gitlab/templates.test.mjs` runs templates against GitLab CE 19.6.1.
`scripts/template-places/places.test.mjs` runs them against Gitea 1.25, a Kubernetes 1.34 API server and Argo
CD 2.6. The cluster has no node, so objects are created and nothing is deployed. The
[research log](../research-log/2026-12-27-fresh-backstage-templates.md) has the share of templates that work.

Reopen when a run differs from its confirmed preview, when connectors can act for each other, or when a
team needs one of the actions that are not done.

## More Information

### Third-party permission

`crypto_box`, `sha1` and `flate2` are Apache-2.0 or MIT, and are linked as they
are. The tests run Gitea (MIT), k3s (Apache-2.0), Argo CD (Apache-2.0), Valkey (BSD-3-Clause) and GitLab CE
(MIT) as unmodified images, which are not distributed. The Apache-2.0 and MIT sources of the community's
actions were read for behavior; none is copied.
