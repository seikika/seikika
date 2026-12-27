---
id: D01M86J769VGE6K5FJJQ76EP4AA
decided: 2026-11-24T14:00:00Z
---

# An org portal lists its children by git URL, and the shortest federated action is two short manifests

## Decision Outcome

**Extends D01M86BY3YQX3SA1W99QXF1QA1H.** Round 1 of the actions DX Benchmark
([experiments/actions-ab](../../experiments/actions-ab/README.md)) showed agents in the Seikika arm
spending most of their calls on glue: a workspace connector and a `Portal` kind to declare, a
script to keep each child's checkout current, a signing key to generate and keep, and an auth mode
to find. None of it was the action. Each of these is now Seikika's default, so an org portal is
a list of repositories and a repo's action is its inputs, its approvers and its command.

1. **`federation.children: [{git, branch?, key?}]`.** `git` takes anything `git clone` does, a
   path relative to the manifest included. The key defaults to the last segment of the URL,
   without `.git`, and the child is offered as `portal:<key>`. The model expands the list into
   the connector, the `Portal` kind, `federation.portals` and `runners.local.portals`, unless
   the manifest declares them itself. Seikika keeps one clone per child under the state
   directory, at `branch` (default `main`).
2. **Children are read again before they are used.** A served parent refreshes its children
   before it lists, previews or runs an action, and the executor brings the child's clone to its
   origin branch before the child previews or runs. A key pinned and pushed by a child counts on
   the next request, not after a refresh interval.
3. **The parent keeps its own signing key.** With `federation.portals` set and no `signingKey`,
   the served portal generates an Ed25519 seed once, keeps it at
   `<state>/served/<portal>/signing-key` (mode 0600), and returns its public key as
   `approval_key` from `GET /v1/actions`. `seikika run --url <server>` prints the line a child
   pins. A request whose child doesn't pin it is refused with that line (exit 2).
4. **Actions on `kind: Portal` in a repo portal need no kind.** The portal declares a `self`
   entity of kind `Portal` for itself.
5. **An action's `scope` defaults to `day2` and its `permission` to `can_run_actions`.**
6. **`seikika serve --help` says how people sign in**: with `--as` on a loopback address (the
   existing default), and otherwise through the `SEIKIKA_AUTH_MODE` it lists.
7. **Children that can't be read are listed**, as `unreadable` with their error, instead of
   silently offering nothing.
8. **An action's inputs may say `additionalProperties: false`** on an object (D58's subset grows
   by that one keyword). A form never sends fields it doesn't show, and undeclared inputs were
   already refused; agents write it by habit, and round 1 runs deleted it to get past
   `seikika validate`.
9. **A landed change says what it checked, and lands only what was previewed.** The record's
   `verification.files` lists each changed file with the blob the commit wrote and whether the
   fetched base has it, and `checked` says so in a sentence. A `change` run whose file diffs
   differ from the confirmed preview (the base moved) fails before it commits. Its commit
   carries `Approved-By` beside `Seikika-Run` and `Requested-By`, and a parent's clone commits as
   Seikika rather than the host's global git identity. The dry run before round 2 wrote a
   61-line script to re-read the file, not knowing Seikika already did.
10. **`seikika run` exits 4 for an `unverified` run**, not 0: the executor finished, but nothing
    observed its effect, and a script that checks only the exit code should not read that as
    done. A failed fetch of the base fails a landed change rather than reading back the run's
    own push. `seikika run` reads `SEIKIKA_URL` and `SEIKIKA_AS`, as the read commands do. Round
    1's seikika-3 wrapped `--url` and `--as` in a script, and round 2's seikika-2 wrote one to
    tell `unverified` from `succeeded`.
11. **`seikika serve --detach` starts a server in the background and returns once it is
    ready** (its first snapshot is in), printing its URL, pid, log, approval key and run records directory; `--stop`
    stops it and waits. The pid and log sit in `served/<portal>/` beside the runs and the key. The
    federated-actions README lists every action and federation field in one table. Every Seikika
    run in round 2 dumped `manifest.schema.json` with Python to find those fields, and started
    the org portal under tmux with `sleep` and a pane capture, only to read the key its children
    pin; those calls are most of the gap to the vanilla arm's tool calls.
12. **A change's commit message names the run.** `message` takes `{action}`, `{run}`,
    `{entity}` and `{inputs.<name>}`; `branch` takes only `{action}` and `{run}`, because an
    input can hold what a branch name cannot. `seikika validate` refuses any other placeholder,
    since it would be committed literally. A dry run before round 3 wrote `{successor}` in a
    message and committed a second time to take it out.
13. **Ready means the children are read.** A portal with `federation.children` answers
    `/readyz` only once its snapshot holds the first read of them (successful or not), and a
    preview or run that arrives before then waits for it. So `serve --detach`, which returns on
    `/readyz`, is followed by a preview that finds the children's actions; in the same dry run
    one got `404 not-offered`, and the agent wrote a start script that polled for the actions.
14. **A change its base already has succeeds without a commit.** When the command changes no
    files on the fetched base, the run records the commit it ran on (`outputs.at`), fetches the
    base again, and is observed (`verification.by: base`, no files) if the base is still that
    commit; a base that moved or cannot be fetched fails the run. The preview warns that nothing
    will be committed. In round 3, seikika-2 repeated a request whose content was already on
    main, got `unverified` ("no postcondition"), and spent five calls redesigning the action
    around it.
15. **`seikika test` runs action cases.** A test file's `runs:` requests an action as someone,
    approves it as others, optionally makes the origin reject the push, and expects a state,
    refused approvals, error text and the files on the base. Each case runs the real lifecycle
    in a scratch clone whose origin holds the base with the working tree on top (what a push
    would land, uncommitted edits included), so nothing lands and nothing is recorded ([federated-actions.md](../design/federated-actions.md) §6.5). In round 3 every
    Seikika run rehearsed invalid inputs, self-approval, carol's approval and a rejected push
    against the live org portal and the real origins, about ten tool calls, with a hook added to
    the real origin and removed again; the vanilla arm tested the same on a scratch copy in one
    call. Rejected: a `--dry-run` that stops before the push (it would not show the rejected
    push or the check on the base), and testing through a served portal (it needs the key
    pinned and the server up, and leaves runs in the history).
16. **A test file's `defaults` holds what every case shares.** Each case starts from them; its
    own fields replace them, except `inputs`, which merge key by key, and an input set to `null`
    is left out. Misspelt keys are refused in `defaults` as in a case. In round 4 the test files
    were the largest part of every Seikika run, 66 to 74 lines per repository, most of it the
    action, requester, inputs and approvers repeated in each case. Rejected: YAML anchors
    (agents rarely write them, and `<<` merges are not in YAML 1.2), and a per-case `extends`
    (one shared base covers the cases seen so far).
17. **An unknown key that is the tail of a value says so.** When an unknown input or schema
    keyword contains whitespace and has no value, the error adds that the value was probably
    cut at a comma inside unquoted `{…}`. In round 4 a flow mapping such as
    `{reason: Replaced by x, which is better.}` produced `which is better. is not an input`,
    and agents spent retries finding the comma.
18. **An action several repositories offer is a standard file, the same in each.** A
    repository's `seikika.yaml` keeps its name, owner and an `include`; the included
    `actions/<name>.yaml` holds `federation`, `tests` and the action, and the parent reads a
    child's `federation` from the merged manifest. A precondition refers to the repository as
    `entity.name`, and `{portal}` in a test case is the portal under test, so neither file names
    its repository (stories S3, S10: a fleet adopts one standard, and drift shows as a
    different file). In round 5 every Seikika run kept three near-copies of each file, which
    differed only in the portal's name, a precondition naming the repository and test inputs,
    so each copy counted as lines to maintain. The `add-action` skill now covers the whole path,
    from layout to handoff: each run had spent five to seven calls reading the skills, the
    example and `--help` before writing anything. Rejected: a default portal name from the
    directory (a manifest names itself, and a parent tells children apart by key), and
    distributing the standard as a package (pins and installs add steps before the first run).

## Pros and Cons of the Options

Rejected: a hosted registry of children (a second source of truth beside git), and cloning on
every request (slow, and a network failure would hide every action).

## More Information

Owning docs: [federated-actions.md](../design/federated-actions.md) §5,
[examples/federated-actions](../../examples/federated-actions/README.md).
