---
title: Federate repository actions
description: Offer actions from several repositories through one parent portal and verify an approved run.
sidebar:
  order: 9
---

Each team wants to review its own action definitions in Git. Developers want one place to request a change. How do you give them both?

With **action federation**, the parent portal lists the actions from each child repository and records approvals. The repository keeps the definition and pins the keys of the parents it trusts to approve requests.

This tutorial runs one approved action against a disposable local Git repository. You need Bash, Git, `jq`, and [Seikika](/start/install/) with its [federation connector](/connectors/federation/). You also need a clone of the [Seikika repository](https://github.com/seikika/seikika) for the example files. Start in the root of that clone. The tutorial uses a local identity for each role.

## 1. Set up the parent and child

Create a checkout named `service` and copy the example action into it. Then move to the practice directory, create a local Git origin, and push the checkout to it. The remaining commands run from the practice directory.

```bash
practice_dir=$(mktemp -d)
git init -b main "$practice_dir/service"
cp -R examples/federated-actions/minimal-repo/. "$practice_dir/service/"
cd "$practice_dir"
git init --bare -b main service.git
git -C service add .seikika
git -C service -c user.name='Seikika example' \
  -c user.email='example@example.com' commit -m 'Add action example'
git -C service remote add origin "$practice_dir/service.git"
git -C service push origin main
```

Create the parent manifest. The child key `service` gives the action its target ID, `portal:service`. The parent has one child, so the later commands can leave out `--entity portal:service`.

```bash
mkdir org
cat > org/seikika.yaml <<'MANIFEST'
apiVersion: seikika.com/v1alpha1
portal: {name: org, owner: 'group:platform', seikika: "0.22"}
federation:
  children:
    - {git: ../service.git, branch: main, key: service}
MANIFEST

seikika validate org
run_org() {
  SEIKIKA_STATE_DIR="$practice_dir/state" seikika run --portal "$practice_dir/org" "$@"
}
run_org -o json | jq '{actions: [.actions[].name], approval_key}'
```

Look for `add-code-of-conduct` and an `approval_key`. The key is public. In practice, Seikika keeps the corresponding signing key in the state directory.

## 2. Pin the parent's approval key

The copied example contains a placeholder key. Replace it with the public key, then commit it to the local origin. The parent reads the child from that origin.

```bash
approval_key=$(run_org -o json | jq -er '.approval_key')
action_file=service/.seikika/actions/add-code-of-conduct.yaml
sed "s/ed25519:0\{64\}/$approval_key/" "$action_file" > "$action_file.tmp"
mv "$action_file.tmp" "$action_file"
seikika validate service/.seikika
git -C service -c user.name='Seikika example' \
  -c user.email='example@example.com' commit -am 'Trust the practice parent'
git -C service push origin main
```

## 3. Preview, approve, and verify

Preview the action as Ann. Check that the preview adds `CODE_OF_CONDUCT.md` before taking the next step.

```bash
run_org add-code-of-conduct -i contact=conduct@example.com --as ann -o json > preview.json
jq '{effects, blockers, approval}' preview.json
```

Use the confirm token from the preview with the same inputs. The request exits with status 3 and returns `awaiting_approval`. The file has not reached the origin yet.

```bash
confirm_token=$(jq -er '.confirm_token' preview.json)
run_org add-code-of-conduct -i contact=conduct@example.com --as ann \
  --confirm "$confirm_token" -o json > request.json
```

Use the returned run ID to approve as Bob. Seikika refuses a requester who tries to approve their own run.

```bash
run_id=$(jq -er 'select(.state == "awaiting_approval") | .id' request.json)
run_org --approve "$run_id" --as bob --wait
run_org --verify "$run_id" --as ann -o json \
  | jq '{state, approved_by: .approval.approved_by, verification}'
git --git-dir=service.git show main:CODE_OF_CONDUCT.md
```

Look for `succeeded`, Bob's approval, and the example contact address on the origin. You can delete the temporary directory after reviewing the run and its files.

## Configure a shared parent

1. Add each child under `federation.children`. Set its `git` URL and the branch to read, which defaults to `main`. Use `key` to give it a stable target ID. Without `key`, the repository name supplies the ID.
2. Create the key that signs approvals with `openssl rand -hex 32`. Keep it in your secret store and pass it to the parent in an environment variable. Set `federation.signingKey` to the name of that variable. A parent outside `dev` mode needs it. Without it, actions that need the parent's approval stay blocked.
3. [Deploy the parent with authentication](/operators/deploy/). Keep its state private and persistent. People with access to development identities or the checkout's signing state can act as approvers.
4. Obtain the public approval key from the served parent and pin it in each child's `federation.acceptApprovalsFrom` as `{portal: PARENT_NAME, key: PUBLIC_KEY}`. Commit the change to the child's configured branch. Use the served parent's URL to request and check its runs.
5. For execution in the parent's clone, set the child's `federation.runner` to `{type: local}`. Limit the parent to trusted children with `federation.runners.local.portals`. Grant its Git credentials access to the repositories and branches the actions need. From the release after 0.22.0, the parent uses its own clone of each child that has a `git` URL. A child without one runs in its own directory, so keep that directory where no connector can write.
6. Give requesters and reviewers the [action workflow](/users/actions/). Use [the forge examples](https://github.com/seikika/seikika/tree/main/examples/federated-actions) for GitHub, GitLab, mixed hosts, and execution through a child's CI system.

Use a parent you trust to sign approvals and select source revisions. Review changes to action definitions and permissions as you would changes to CI workflows.

## Diagnose a federation problem

| Symptom | Check |
|---|---|
| The action is missing | Check the parent list's `unreadable` entries, Git access, and the branch that contains the child's `.seikika/seikika.yaml`. |
| `child-refuses-approvals` | Compare the child pin with the public key from this parent. Check the parent name and confirm the pin is on the branch the parent reads. |
| `no-runner` or `runner-not-allowed` | Check the child's runner and the parent's runner policy. |
| A push is rejected | Check the run record, credentials, and branch protection. Use a review branch if the destination requires a merge. |

Current federation covers action discovery, approvals, execution, and verification. A served parent can also show its children's reports through [`federation.reportSources`](/operators/access/#give-a-parent-portal-a-read-token). Catalog and score roll-up across children remain proposals. See [what Seikika supports](/concepts/capabilities/).
