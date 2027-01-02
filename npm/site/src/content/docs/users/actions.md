---
title: Test and run an action
description: Try an action in a disposable checkout, review its preview, and verify its result.
sidebar:
  order: 3
---

A developer requests a file update. Before anyone changes the repository, the portal checks the inputs and shows what would change. This is a **self-service action**. The operator defines which changes people can request.

You can run actions from a repo portal or parent portal with the CLI. A served portal also accepts HTTP and Model Context Protocol (MCP) requests. If the action needs approval, preview it in the checkout and submit the request through the parent portal.

## Try the action playground

Try the Git example as the requester, reviewer and executor. Clear the finding yourself before the proposal takes effect. Does the proposal get credit?

In the rollback example, change the proposed effect before Bob approves it. Check the dispatch count to see whether anything ran. The simulation uses the same Rust code as the server to record the sequence of events.

<iframe title="Interactive self-service action playground" src="../../action-playground/index.html" loading="lazy" width="100%" height="740"></iframe>

[Open the playground in its own tab](/action-playground/). [Run the examples and inspect their tests](https://github.com/seikika/seikika/tree/main/examples/action-playground).

## Try action tests without changing a real repository

From a [Seikika source checkout](/start/install/#build-from-source), use Bash and a CLI on `PATH`. Copy the example out of the checkout so the test has a disposable Git repository.

```bash
practice_dir=$(mktemp -d)
cp -R examples/federated-actions/minimal-repo/. "$practice_dir/"
git -C "$practice_dir" init -b main
git -C "$practice_dir" add .
git -C "$practice_dir" -c user.name='Seikika example' \
  -c user.email='example@example.com' commit -m 'Add action example'
(
  cd "$practice_dir"
  seikika validate .seikika
  seikika test .seikika
)
```

The test runs approved and refused requests in scratch copies. Look for passing cases for an approved change, invalid input, refused approvers, and a rejected Git push. The example leaves the practice repository's commit unchanged. Delete the practice directory when you finish.

## Request an action in the portal

In a portal with **Run history**, open **Create and request** or use the action link on the target's catalog page. Choose an action from the list, fill in its form, and select **Preview action**. Check your answers, the requested changes, approvers, and verification condition before submitting. **Change answers** takes you back to the form, which keeps what you entered. Then get a fresh preview.

After submission, the page shows the steps from your request to the checked result, and who still has to approve it. It keeps itself up to date while it is open. Select **Open run details** for the full record. Use **Copy run link** to share the same record with an approver.

**Run history** lets you return to it later. The detail shows the run's status and timeline. Recipients of a shared link see the fields their own account can access.

When the portal checks a target condition, look for the observed snapshot under **Verification evidence**. If **Cancel run** is available, check the confirmation for what can continue in an external system.

If submission returns an uncertain result, check **Run history** for an admitted run before repeating the request. If a run stopped while its effect was unknown, compare its requested changes and run ID with the target system's own records.

<a id="request-an-action-on-a-portal"></a>

## Request an action from the CLI

1. Ask the portal operator which actions are available and which identities can request them. Use `seikika run` from a portal checkout to list its actions. For a served portal, add `--url` and authenticate on each call. If `SEIKIKA_URL` is set, the command uses that portal, so unset it to work with the checkout.
2. Preview the selected action with `seikika run ACTION --entity ENTITY -i KEY=VALUE`. Replace the uppercase names with the action name, target entity ID, and required input. Read what the action would change, any blockers, and who must approve.
3. Use the same command with `--confirm` and the preview's confirm token when you are ready to request the change. If you already submitted the request, check its run and the target's records before previewing again. A served portal accepts each token once.
4. Save the run ID and check it with `seikika run --verify RUN_ID`. Use the same portal and authentication as the request.

| State | What to check |
|---|---|
| `awaiting_approval` | Send the run ID and parent portal to an authorized approver. |
| `confirmed`, `approved`, `running`, `executor_succeeded` or `verifying` | The portal is working on the run. Check it again. |
| `proposed` or `dispatched` | Follow the review branch or workflow, then check the run again. |
| `succeeded` | Seikika observed the required result, such as a commit on the target branch. |
| `failed` or `unverified` | Read the run record and inspect the target before retrying. An effect may already have occurred. |
| `timed_out` | The portal did not see the expected result before the deadline. Inspect the target before retrying. |
| `rejected` or `cancelled` | Check the reason in the record before requesting another run. |

## Review an approval request

Check the requester, inputs, and proposed effects on the parent that holds the run. The requester cannot approve their own run. In a local practice parent, Bob can inspect, approve, or reject a request with `seikika run --verify RUN_ID --as bob`, `seikika run --approve RUN_ID --as bob --wait`, or `seikika run --reject RUN_ID --as bob`. Replace `RUN_ID` with the request's ID. For a complete local exercise with the expected results, see [Federate repository actions](/operators/federate-actions/).

On a shared server, sign in as a person who qualifies for the action. In a portal with **Run history**, open the run link and look for **Review request**. Check the requester, target, and requested changes, then select **Approve** or **Reject** and confirm your decision. The last required approval can start the action. The HTTP approval route requires interactive authentication. Use the portal sign-in provided by your operator.

A proposed Git change can exit with status 0 while it waits for a merge. A dispatched workflow can also exit with status 0 while it runs. For scripts, read the state in `-o json` and check the run again until you have the result you need.

See [Define a self-service action](/operators/actions/) for inputs and tests, [HTTP API reference](/users/api/#action-runs) for endpoints, or [CLI reference](/start/cli/) for the flags and exit codes.
