---
id: D01MATG6XBJJGQCJ3Y4W6Y1CK6H
decided: 2026-12-27T01:00:00Z
---

# The GitHub connector runs Backstage templates as they are

## Context and Problem Statement

[backstage-compatibility.md §3](../design/backstage-compatibility.md) said "not now" to
scaffolder actions, and a repository template replaced only plain `values.name` text. Of 720 public
templates in the working half of `experiments/backstage-templates`, that ran none.

## Considered Options

Running Backstage's scaffolder beside the portal gives every action, at the price of a Node
service with its database and plugins, which is what a team leaves. Converting to Seikika's own template format
loses conditions, loops and filters. Letting templates name their own web addresses would give anyone who can
edit a template the connector's network position.

## Decision Outcome

**A team keeps its Backstage template files. The GitHub connector runs them with the expression engine that
Backstage uses, shows every change first, and `seikika template import` writes the settings around them.**
Owner: the maintainers. About the box: a template is a tool that a team already has, and it still works in
Backstage.

| Question | Answer |
|---|---|
| Convert or run? | Run. A converted copy drifts from the original, and a team that is comparing needs both products on one file |
| Whose engine evaluates `${{ }}` and skeletons? | `nunjitsu` 0.7.0, which `scaffolder-backend` 4.3.2 uses, unmodified, in QuickJS through `rquickjs`. It gets no files, network or clock. A second implementation in Rust would differ in ways nobody lists |
| Where do steps run? | In memory, in the connector (`seikika-scaffold`). No template gets a shell |
| How is a preview honest? | The preview and the run go through the same code. The run compares its changes with the confirmed ones before it sends any, and each one again as it makes it. Only GitHub's own answers, such as a commit or a number, may differ from what the preview predicted. The template's commits are pinned; the clock and random choices follow from the request |
| What bounds a template? | Limits on files, bytes, repeated steps, changes, computing and waiting. A connector serves one command at a time, so one template must not hold it |
| Whose access? | The connector's, limited to its `org` and the template's `owners`, and to sources it lists. A person's token is not used |
| What of a step for another tool? | The operator maps it to a workflow or leaves it out. An unmapped one blocks the preview. Web requests go only to addresses that the operator lists |
| Undeclared inputs | A warning. Backstage refuses them since its schemas moved to zod, which stops many public templates |
| `copyWithoutRender` | Ignored, as in Backstage 4.3.2, with a warning that names its successor |

## Confirmation

The [research log](../research-log/2026-12-27-public-backstage-templates-in-seikika.md) has the
comparison with Backstage and the share of templates that work. `examples/backstage-templates/acceptance.mjs`
takes one from import to a repository through a served portal. `scripts/github-emulate` checks each request
against GitHub's published API description. Nothing was created on GitHub.com.

Reopen when Backstage changes its engine or the meaning of a built-in step, when a run differs from its
confirmed preview, or when publishing to GitLab is asked for.

## More Information

### Third-party permission

nunjitsu, jsonata, picomatch and rquickjs are MIT, yaml is ISC and QuickJS is MIT.
All allow redistribution with their notices, which `crates/seikika-scaffold/engine/LICENSES.txt` carries for
the bundled files. Backstage's Apache-2.0 sources were read for behavior; none is copied.
