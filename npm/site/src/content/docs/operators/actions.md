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

Each approval entry needs an approval. A user entry names one person. A group entry needs an eligible member of that group. A nested list such as the one above needs one member of that list. The requester cannot approve. A shared parent resolves group membership using its authorization model.

## Design the form

The portal builds the form from `inputs`. In the Next edition, the form can follow what the requester chooses:

```yaml
inputs:
  type: object
  required: [name, provider]
  properties:
    name: {type: string, x-seikika-placeholder: checkout-api}
    owner: {type: string, x-seikika-entities: [Group]}
    provider:
      type: string
      enum: [aws, gcp]
      enumNames: [Amazon Web Services, Google Cloud]
  allOf:
  - if: {properties: {provider: {const: aws}}, required: [provider]}
    then:
      required: [account]
      properties:
        account: {type: string, pattern: '^[0-9]{12}$'}
    else:
      properties:
        project: {type: string}
  x-seikika-sections:
  - {title: The service, inputs: [name, owner]}
  - {title: Where it runs, inputs: [provider, account, project]}
```

| To | Use |
|---|---|
| Show a field only when it applies | `allOf` with `if`, `then` and an optional `else`. A condition compares inputs with `const`, `enum` or `not`. |
| Group and order fields | `x-seikika-sections`. Inputs that no section lists come last. |
| Label choices | `enumNames`, with one label for each value of `enum`. |
| Offer several choices | An `array` whose `items` have an `enum`. The form shows checkboxes. |
| Take a list of text | An `array` of strings. The form takes one entry on each line. |
| Take text with several lines | `x-seikika-widget: textarea`. |
| Suggest entities from the catalog | `x-seikika-entities` with the kinds to suggest. The action receives the entity's ID. |

A hidden field is never sent. A request from the CLI or an agent that sets an input whose condition does not hold is refused, with the condition in the message. In a precondition or other CEL expression, test a conditional input with `has(inputs.account)` before you read it.

A requester can type any text into a field with suggestions. The portal does not say whether an entity exists, because that could reveal one the requester cannot see. Check the value in your executor when it must be a real entity.

## Choose an executor and a verification method

| Goal | Configuration |
|---|---|
| Propose a repository change for review | Use `executor.type: change` with `land: propose`, the default. Seikika pushes a review branch and checks whether the commit reaches the base. |
| Land an approved change directly | Use `land: push` when the destination allows the push. The preview shows the proposed file edits. The run checks the commit and its changed files on the base. |
| Have a connector carry out the change | Use `executor: {type: connector, connector: NAME}`. The connector lists the action in its registration's `capabilities.actions` and receives `preview` and `run` commands on its session. |
| Create a repository from a template | In the Next edition, use the GitHub connector's `templates` setting. Follow [Create a service from a template](https://seikika.com/next/operators/create-service/). |
| Run a command or dispatch a workflow | Use `command`, `github-workflow`, `gitlab-pipeline` or `webhook`. Set `expect.postcondition` to a check that demonstrates the effect. |

Keep a repository change's effects inside its worktree. Seikika previews a `change` by running its command in a scratch worktree, then showing the diff. A side effect outside that worktree can happen during preview. Put access credentials in the executor's environment through the configured secret mechanism. Use the least access needed for the target.

`succeeded` means Seikika observed the expected result. A completed command with no postcondition, or with a condition that was already true, can finish as `unverified`. In the Next edition, a run can also tell the requester what it made. Return `links` as a list of `title` and `url`, and `text` as a list of `title` and `content`, in the run's outputs. For a `command`, print them as the last line of its output, in one JSON object. The run's page shows web addresses as links and the rest as plain text.

See the [executor and action schema](https://github.com/seikika/seikika/blob/main/crates/seikika-model/schema/manifest.schema.json) for all executor types and options.

## Test allowed and refused requests

From the practice checkout, run:

```bash
seikika validate .seikika
seikika test .seikika
```

Expect five passing cases. They check who may approve, what happens with invalid input, what happens when a precondition blocks a run, and how a run fails when the origin rejects its push. The approved case checks the exact file on the scratch base. `seikika test` uses scratch repositories and leaves the real origin alone.

When you add an action, include a case that checks the expected effect and cases for its most likely refusals. Start from the [example test file](https://github.com/seikika/seikika/blob/main/examples/federated-actions/minimal-repo/.seikika/tests/add-code-of-conduct.test.yaml). For a group approval case, set `members` in the test so the fixture can resolve who belongs to the group.

## Check the action from the portal

In a portal with **Run history**, use a disposable target and sign in with the same permissions as a requester. Find the action from **Actions** and open **Action configuration** to check the target kind, executor, required permission and approval policy. Preview it and compare the displayed target and effects with the intended change. For a federated action, check the preview from the parent that will receive the request.

Exercise an eligible approver and a requester who cannot approve their own run. After the executor finishes, compare the run's verification evidence with the target. Publish an incomplete observation first when the condition depends on several facts. Check that the portal shows success only after all required facts are present.

See [Test and run an action](/users/actions/) for request, approval, and recovery steps.
