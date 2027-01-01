---
title: Change a portal
description: Validate the manifest, run fixture tests, and compare the change with its base revision.
sidebar:
  order: 2
---

A valid manifest can still change who sees a private repository. Before you merge, check the configuration, run the portal tests and compare the proposed scores and permissions with the current ones.

## 1. Validate and test the candidate

From your portal repository, set `portal_dir` to the relative path to the directory that contains `seikika.yaml`. Replace `portal` in this example with that directory or use `.` if the manifest is at the root.

```bash
portal_dir=portal
seikika validate "$portal_dir"
seikika test "$portal_dir"
```

Look for zero validation errors and passing expectations. `seikika test` says `no tests` when the portal lists none. If validation fails, fix the file and location in the diagnostic. If an expectation fails, check the fixture and the rule against the behavior you intended.

## 2. Compare against the base revision

Use a worktree to preserve any includes and related files from the base revision. In this example, the base is the fetched `origin/main`. Choose the base of your pull request if it differs.

```bash
base_dir=$(mktemp -d)
git worktree add --detach "$base_dir" origin/main
seikika plan "$portal_dir" --local --base "$base_dir/$portal_dir/seikika.yaml"
git worktree remove "$base_dir"
```

Read the entity, score, and access changes. The local plan compares both manifests against the candidate's fixtures. If a candidate drops a repository from silver to bronze, find the rule that changed while both versions read the same fixture. The reviewer can then accept the policy change or ask for a correction. Include examples of entities that gain or lose access when reviewing an authorization change.

## 3. Compare against the running portal

Fixtures show only the cases that someone wrote down. A portal administrator can compare the same change over the records that a running portal holds:

```bash
export SEIKIKA_TOKEN=...
seikika plan "$portal_dir" --remote https://portal.example.com
```

The command sends the manifest with its includes, and the portal compares it with the manifest that it runs. The records stay in the portal, and nothing there changes. The last line names the portal and the version of its records.

Treat the output as private. It can name any entity, field value or permission in the catalog, whoever may see them in the portal. Post it only where everyone may read that.

The portal knows only what its connectors have already read. A connector or a kind of record that you are adding has no records there yet, so check it with fixtures. The comparison covers the permissions that the manifest writes, but not an edit to the access model file. Test that with [policy tests](/operators/access/#configure-permissions).

The Markdown output lists up to 100 changes of each sort and says how many more there are. Use `--format json` for all of them.

See the [manifest reference](/operators/manifest/) for configuration fields and the [deployment checks](/operators/deploy/#verify-the-rollout) for what to verify after rollout.
