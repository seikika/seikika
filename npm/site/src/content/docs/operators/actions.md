---
title: Define a self-service action
description: Configure action inputs, approvals, execution, and tests before offering it to users.
sidebar:
  order: 8
---

Define an action in the repository that owns the change. The definition states what a user can request, who must approve, and how Seikika checks the result. Follow [Federate repository actions](/operators/federate-actions/) when people should request actions from a shared parent.

## Define the change and its inputs

Use the [practice repository](/users/actions/#try-action-tests-without-changing-a-real-repository) to try the example with an [installed Seikika CLI](/start/install/). Its manifest includes the files under `.seikika/actions/`. The example adds a code of conduct with an address provided by the requester.

This excerpt shows the action's fields. The practice file also configures its federation runner and test file.

```yaml
actions:
  - name: add-code-of-conduct
    kind: Portal
    description: Add a code of conduct with a contact address.
    approval: "[['user:ann', 'user:bob']]"
    inputs:
      type: object
      required: [contact]
      properties:
        contact: {type: string, pattern: '^[^@\s]+@[^@\s]+$'}
    preconditions: ["!inputs.contact.startsWith(entity.name + '@')"]
    executor:
      type: change
      land: push
      base: main
      run: >-
        printf '# Code of conduct\n\nReport conduct issues to %s.\n'
        "$SEIKIKA_INPUT_CONTACT" > CODE_OF_CONDUCT.md
```

`kind: Portal` targets the repository portal. The JSON Schema checks the input before preview. The command receives it as `SEIKIKA_INPUT_CONTACT`. The precondition uses Common Expression Language (CEL) to block a contact that starts with the repository's own name before the `@`.

Each approval entry needs an approval. A user entry names one person. A group entry needs an eligible member of that group. A nested list such as the one above needs one member of that list. The requester cannot approve. An access token cannot approve either, so a portal in `token` mode has nobody who can. A shared parent resolves group membership using its authorization model.

This holds for every executor except a `change` with `land: propose`, which is the default. **There, merging the proposed branch is the approval, and Seikika does not check who merged it.** The requester can merge their own change if the repository lets them. Protect the base branch and require a review from the approving team, for example with a `CODEOWNERS` rule. To have Seikika collect the approvals, use `land: push`.

Write `inputs` even for an action that takes none, as `inputs: {type: object, properties: {}}`.

### Say who may request it

In a portal with an [authorization model](/operators/access/#configure-permissions), a person needs the `can_run_actions` relation on the target. Without it, everyone gets HTTP 403, administrators included. Define it on each type that has actions. A portal that `seikika init` made from catalog files has it from release 0.20. In an older one, add this line to `type component` in `authz/model.fga`:

```text
    define can_run_actions: owner or member from owner or admin from portal
```

To use another relation for one action, set the action's `permission` to its name. Then [roll out the change](/operators/access/#roll-out-a-shared-policy-on-postgres).

## Choose an executor and a verification method

| Goal | Configuration |
|---|---|
| Propose a repository change for review | Use `executor.type: change` with `land: propose`, the default. Seikika pushes a review branch and checks whether the commit reaches the base. |
| Land an approved change directly | Use `land: push` when the destination allows the push. The preview shows the proposed file edits. The run checks the commit and its changed files on the base. |
| Have a connector carry out the change | Use `executor: {type: connector, connector: NAME}`. The connector lists the action in its registration's `capabilities.actions` and receives `preview` and `run` commands on its session. |
| Create a repository from a template | In the Next edition, use the GitHub connector's `templates` setting. Follow [Create a service from a template](https://seikika.com/next/operators/create-service/). |
| Run a command or dispatch a workflow | Use `command`, `github-workflow`, `gitlab-pipeline` or `webhook`. Set `expect.postcondition` to a check that demonstrates the effect. |

**A `change` edits the Git checkout that contains the directory where you started `seikika`, not the repository of the target.** The preview names the branch, but not the repository. Start the server inside the checkout that the action changes, for example with `cd portal` and then `seikika serve .`. To change each component's own repository, declare the action there and [federate it](/operators/federate-actions/).

Keep a repository change's effects inside its worktree. Seikika previews a `change` by running its command in a scratch worktree, then showing the diff. A side effect outside that worktree can happen during preview. A `change` or `command` starts with a cleared environment. To pass it a credential, set the variable on the server and list its name in the executor, such as `secrets: [DEPLOY_TOKEN]`. Use the least access needed for the target. A `command` runs in the directory where you started `seikika`.

### Say how a command is checked

A command must declare how its effect is checked. Conditions are CEL expressions over `inputs`, `policy` and `entity`, which is the target with its catalog fields. A postcondition can also use `outputs`, which the executor returns.

```yaml
    executor:
      type: command
      run: printf '# %s\n' "$SEIKIKA_INPUT_TITLE" > "$SEIKIKA_INPUT_PAGE"
    expect:
      postcondition: "!(inputs.page in entity.brokenLinks)"
      refresh: [{connector: workspace, kind: doc, ids: "[entity.id]"}]
      within: 1m
```

`refresh` asks the connector to read the target again before the check. Its `kind` is a record kind from the connector's `records`. Leave `refresh` out if the connector cannot read one entity, as in a portal that reads `catalog-info.yaml` files. `seikika validate` tells you. `within` is required. Without `refresh`, make it longer than the portal needs to notice the change. If nothing can observe the effect, write `unverified: true` in place of `expect`. Every run then finishes as `unverified`.

A command receives each input as `SEIKIKA_INPUT_` and its name, all inputs as JSON in `SEIKIKA_INPUTS`, the target in `SEIKIKA_ENTITY`, the run in `SEIKIKA_RUN_ID`, and the requester in `SEIKIKA_ACTOR`. If you set `preview: true` on it, the command also runs for the preview. Check `SEIKIKA_PHASE` there and change nothing when it is `preview`.

`succeeded` means Seikika observed the expected result. A completed command with no postcondition, or with a condition that was already true, can finish as `unverified`. See the [executor and action schema](https://github.com/seikika/seikika/blob/main/crates/seikika-model/schema/manifest.schema.json) for all executor types and options.

## Replace a Backstage scaffolder action or form

An action runs one executor. It has no list of steps, conditions between steps or shared workspace. Put a sequence in one script or CI workflow.

| Your scaffolder action's code | Use |
|---|---|
| Edits files in a repository | `change`, with your script as `run` |
| Needs Node packages, or takes minutes | `github-workflow` or `gitlab-pipeline`, with the code in that repository |
| Calls one internal service | `webhook`. Seikika checks only the response status, so add a postcondition |
| Is a short command on the portal's server | `command`. The program must be installed there |

`inputs` accepts text, numbers, yes or no, lists and one level of objects, with `pattern`, `enum`, limits and defaults. `seikika validate` refuses `oneOf`, `anyOf`, `if` and `$ref`. There are no forms with several pages and no custom form fields. There is no picker over the whole catalog, such as `OwnerPicker` or `EntityPicker`. `enumFrom` gives the choices from an expression over the action's target, as `entity`, and `policy`. For example, `"['group:web', 'group:payments']"` offers two groups. To let people choose any entity of a kind, make that kind the action's `kind`, so that they choose the target.

## Test allowed and refused requests

From the practice checkout, run:

```bash
seikika validate .seikika
seikika test .seikika
```

Expect five passing cases. They check who may approve, what happens with invalid input, what happens when a precondition blocks a run, and how a run fails when the origin rejects its push. The approved case checks the exact file on the scratch base. For a `change`, `seikika test` uses scratch repositories and leaves the real origin alone.

**For a `command`, the test runs the command for real.** Anything it does outside the scratch copy happens, such as a call to a service or an edit to a file by its absolute path. For such an action, test only the requests that are refused, or point the command at a test system. Connectors still read your real checkout during a test, so a test cannot meet a postcondition about a file that a `command` changes. Check that case in a local portal.

List each test file under `tests` in the manifest, for example `tests: [tests/add-code-of-conduct.test.yaml]`. If `seikika test` prints `0 passed, 0 failed`, no file is listed.

The portal must be in a Git repository. If you made it with `seikika init`, run `git init` in it first.

For a `change` that proposes a branch, expect `state: proposed`. `files` reads the base branch, so it cannot check the proposed content, and approval cases do not apply. Preview the action to see its diff.

When you add an action, include a case that checks the expected effect and cases for its most likely refusals. Start from the [example test file](https://github.com/seikika/seikika/blob/main/examples/federated-actions/minimal-repo/.seikika/tests/add-code-of-conduct.test.yaml). For a group approval case, add `members: {'group:platform': ['user:bob']}` to the case, so that the test knows who belongs to the group.

## Check the action from the portal

In a portal with **Run history**, use a disposable target and sign in with the same permissions as a requester. Find the action under **Create and request** and open **Action configuration** to check the target kind, executor, required permission and approval policy. Preview it and compare the displayed target and effects with the intended change. For a federated action, check the preview from the parent that will receive the request.

Exercise an eligible approver and a requester who cannot approve their own run. After the executor finishes, compare the run's verification evidence with the target.

See [Test and run an action](/users/actions/) for request, approval, and recovery steps.
