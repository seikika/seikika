# Federated Self-Service Actions: Defined Where the Knowledge Is, Run Where the Credentials Are

*Status: design and v1 implementation, 2026-11-24 (D01M86BY3YQX3SA1W99QXF1QA1H). This is about the box:
carrying actions between portals, running them, remembering their runs and reporting their
outcome. The tools are what actions call: CI workflows, `git`, scripts, a template engine. It
revises [federation.md](./federation.md) (D68) and implements [action-runs.md](./action-runs.md)
(D49), which M5 left paused (D64). The market research behind it is summarised in §2, with its
sources at the end. Where it says GitHub, [forges.md](./forges.md) (D01M87AXG095Q0Z0DGGTKYYAM7Y)
generalises it: the same lifecycle on GitLab, Enterprise Server, a hybrid of hosts and plain git,
tested against a real GitLab.*

---

## 1. Conclusion

**An action is declared in the portal of whoever owns its effect, and a parent portal offers it
by reading the declaration, never by copying it. A run goes down to the portal that owns the
effect, which previews, runs and verifies it with its own executor, credentials and gates. A run
succeeds only when its effect is observed.**

- **The four flows of federation.** Two are revised, two are new.

  | Flow | What moves | How |
  |---|---|---|
  | Standards down | Kinds, scorecards, policies, and now actions | Packages a child `include`s (D89). A package action runs in the child that includes it |
  | Results up | Scorecard results, entities | Committed reports and connector records ([federation.md](./federation.md) §4) |
  | **Actions up** | Each child's declared actions, as data | The federation connector's (`builtin:federation`) `portal` records. The parent offers them on the child's entity |
  | **Runs down** | A request to run one, with who asked and who approved | The child runs `seikika run` in its checkout (`runner: local`) or its own CI on whichever forge hosts it (`runner: ci`: a GitHub workflow or a GitLab pipeline, [forges.md](./forges.md)) |

- **One action, one lifecycle, every level.** A repo portal runs its actions with no server
  (`seikika run`). A served portal runs the same definition through REST and MCP. A parent runs a
  child's through the child. All three call one preparation step, so a preview means the same
  thing wherever it is asked.
- **Each side trusts only what it controls.** The parent owns how it reaches a child: which
  checkouts it may run in and which repositories, tokens and API it may dispatch to. A child's
  manifest names a runner but cannot point the parent's credentials anywhere. The child owns
  whether it accepts a parent's approvals: only ones the parent signed, with a key the child
  pinned. A change goes to review, and review is its approval.
- **This fills the gap the market leaves.** Every IDP we surveyed defines actions centrally. The
  repo-level action already exists as the repo's CI workflow, but no portal discovers, governs and
  verifies repo-declared actions. Trust is the reason, and the trust rules in §5.3 are the answer.

## 2. What the market enables, and where each action belongs

The research brief read 13 product families first-hand: Backstage, Port, Cortex, OpsLevel, Roadie,
Spotify Portal, Compass, HCP Terraform, Humanitec/Score, Kratix/Crossplane, GitHub, GitLab and
ITSM. DX's self-service workflows (part of DX Fabric) were read afterwards from its docs, making
14. Its findings:

1. **Every IDP defines actions centrally** (Port, Cortex, OpsLevel, Compass, DX). Repo-declared actions
   reach a portal only through gated doors: Backstage's catalog rules reject the `Template` kind
   by default, and Cortex accepts workflows from git only in a dedicated, allowlisted repository.
   A DX workflow is created in DX's UI or by `workflows.create`, by a Self-Service Admin.
2. **The per-repo action already exists: it is the repo's CI workflow.** Port's GitHub backend,
   Backstage's `github:actions:dispatch`, OpsLevel's CI templates and DX's "Running CI" example
   (an HTTP request to `workflow_dispatch`) are front doors to it.
3. **"Dispatched" is the market's meaning of "done".** Port, OpsLevel and Backstage report a run
   finished when the backend says so. A DX "simple" workflow is complete when its HTTP request
   returns 2XX, and an "event-driven" one when the external system calls
   `workflowRuns.changeStatus`. Only control planes (Crossplane `Ready`, Kratix) and Spotify's
   Fleetshift (a Soundcheck check flips to passing) observe the effect.
4. **Templates drift.** Backstage #14416 and #31361 ("update components generated from templates")
   were closed *not planned*. The tools that solve drift are repo-level: `copier update`,
   `cruft check`, projen, `nx migrate`.
5. **Fleet changes are the fastest-growing central action**: defined once, a pull request per
   repo, done when each repo's check passes (Fleetshift, OpsLevel Maintenance Agent, Port's
   self-healing scorecards).
6. **The strongest gates live in the repo or the target system**: GitHub environments with
   required reviewers and self-review prevention, GitLab protected environments.
7. **Credentials decide where an action can run.** Backstage's threat model warns that the
   scaffolder runs with elevated permissions. Running a repo-declared action with a portal-wide
   credential is the dangerous combination.
8. **One definition for UI, API and MCP is table stakes** (Backstage Actions Registry, Port
   Workflows as MCP tools, Roadie Actions, DX's CLI with its agent skill).
9. **Approval is a named list, and scope is owner-based.** DX's "All users with approval" holds a
   run until one of the workflow's listed approvers accepts it. "Entity owners only" limits an
   entity-scoped workflow to the entity's owners, and DX's docs advise making the entity type
   API-only so nobody can make themselves an owner in the UI. The docs don't say whether the
   requester may approve their own run.

**The rule we draw from it.** Put an action's *definition* at the level that owns the decision it
hides (Parnas), and its *run* where the credentials and gates already are.

| Action (families documenting it, of 14) | Definition home | Run place | Seikika shape | Story |
|---|---|---|---|---|
| Create a service from a template (8) | Company or org | Central: no repo exists yet | A `create` action in the company portal | S8 |
| Deploy, promote, roll back (7) | Repo pipeline, under org policy | Repo CI, behind its environments | `github-workflow` or `gitlab-pipeline` executor in the repo portal | S4 |
| Trigger a pipeline (7) | Repo | Repo CI | `github-workflow` or `gitlab-pipeline` executor | S4 |
| Add a capability to a repo by PR (6) | Org or company package | The target repo | A package `change` action | S3, S9 |
| Provision a resource (7) | Platform defines; repo requests | Platform executor | A central action over a repo-declared request | S11 (deferred) |
| Fix a scorecard failure (5) | The standard's owner | Each repo, by PR | A package `change` action whose postcondition is the rule | S3 |
| Request access, with expiry (4) | Company | Central, as the user | A company action with approvers | S5 |
| Incident and on-call, deploy freezes (5) | Company integration | Central | A company action on the owner's entity | S5 |
| Restart, scale, flags, day-2 runbooks (3 each) | Repo or team | Repo CI or a team package | Repo `command` or team package actions | S1, S10 |
| Decommission (2, weak evidence) | Repo initiates; platform tears down | Central and repo | Deferred until users ask | S12 (deferred) |
| Rotate a secret (0 found) | Unknown | — | Not designed | — |

## 3. Personas

| Persona | Level | Wants | Today |
|---|---|---|---|
| **App developer** | Repo | Run the repo's day-2 operations without a ticket | `gh workflow run`, a Makefile, or a ticket to the platform team |
| **Repo maintainer** | Repo | Own what runs against the repo; approve what matters | Branch protection, environments, CODEOWNERS |
| **Platform engineer** | Company or org | Publish golden paths and fleet fixes once | Backstage templates, Fleetshift-style scripts |
| **Team lead** | Team | Publish the team's runbooks without the platform team | A wiki page, a shared repo of scripts |
| **Approver** | Any | Approve someone else's run, see what it will do | Port approvals, GitHub required reviewers |
| **Agent** | Any | Find an action, preview it, run it, know when it's done | MCP tools that return at dispatch |

## 4. User stories

Each story names the level that defines the action, where it runs, and a check that decides
"done". *Built* stories are exercised by `scripts/m5-acceptance.sh` (§7); its step numbers are in
brackets.

| # | Story | Defined at | Runs at | Done when | Status |
|---|---|---|---|---|---|
| **S1** | As an **app developer**, I want my repo's day-2 operations declared in `.seikika/` next to the code, so the team that builds it runs it, from a checkout or a portal | Repo | The repo's checkout or CI | `seikika run write-readme -i text=…` previews the effect, runs it, and ends `succeeded` only after the repo's facts show it [1] | Built |
| **S2** | As a **repo maintainer**, I want an action that changes code to arrive as a pull request, so review is its approval and nothing lands on main unreviewed | Repo | A branch from the remote's base | The run is `proposed` with the branch and a `Seikika-Run` trailer, stays `proposed` while unmerged, and is `succeeded` once merged and observed on the base [4] | Built |
| **S3** | As a **platform engineer**, I want to publish a fleet fix once, in a package, and run it on every repo that includes it, so a standard doesn't need N teams to act by hand | Org package | Each repo, as a pull request | One org action opens a pull request per repo, and each run succeeds when that repo verifies the merged change [6] | Built |
| **S4** | As a **release manager**, I want deploys to run in the repo's own workflow, behind its own environment reviewers, so a portal can never bypass a gate | Repo workflow | The repo's CI | The run is `dispatched`, tracked to the workflow's conclusion, and verified by the postcondition. The repo's environment rules decide approval | Built (executor and tracking; tested against a fake GitHub API) |
| **S5** | As a **security owner**, I want access-granting actions to need a maintainer's approval, never the requester's own | Company or repo | Where the credential is | A run is `awaiting_approval`; the requester's own approval is refused (`not-an-approver`); another maintainer's approval runs it [3, 7] | Built |
| **S6** | As an **agent**, I want to discover, preview and run actions over MCP or the CLI, and be told "done" only when the effect is observed | Anywhere | Wherever the executor is | `preview_action` returns effects and a confirm token; `run_action` runs it; `get_run` ends `succeeded` with the verification [7] | Built |
| **S7** | As an **approver at the org**, I want to approve a run once in the org portal and have the repo accept it, so a repo portal needs no approval service | Repo (approval rule) | The repo | The repo runs a parent's dispatch only with a grant the parent signed for that run, action version, inputs and effects, verified against the key the repo pinned in `acceptApprovalsFrom`; a forged grant is refused [7] | Built |
| **S8** | As a **platform engineer**, I want "create a service" as a versioned golden path that records its template version | Company | Central | A `create` action whose postcondition is the new repo's entity, with the template version as a field | Built on GitHub ([examples/create-service](../../examples/create-service/README.md), checked by its `acceptance.mjs`), also from an existing Backstage template ([examples/backstage-templates](../../examples/backstage-templates/README.md)) |
| **S9** | As a **repo owner**, I want "update from template" to open a pull request with the template's newer version, and a rule that flags drift | Template's package | The repo | A package `change` action (copier/cruft semantics), verified by the drift rule passing | Designed (S3's mechanism; no reference package yet) |
| **S10** | As a **team lead**, I want my team's runbooks in a team package that only our repos include | Team package | Each including repo | The org portal offers the team's actions only on the repos that include the package [5] | Built (package actions flow up) |
| **S11** | As a **developer**, I want to request a database by declaring it next to my code, fulfilled by a platform-owned action | Request in repo; fulfilment at the platform | Platform executor | — | Deferred: needs an action triggered by a record, not a person |
| **S12** | As a **service owner**, I want a decommission action that archives, tears down and unregisters, verified when connectors no longer see the resources | Repo and platform | Central and repo | — | Deferred: thin market evidence; validate with users first |

**What the stories show.** S1 to S7 and S10 put the definition in the repo or a package and the
run in the repo. Only S5 (access), S8 (create) and S11 (provisioning) need a central executor,
because only they need credentials no repo holds. That is the thin central core Team Topologies and
DORA argue for: most actions belong to the teams that own the effect.

## 5. Federation, revised

### 5.1 What changed from federation.md

[federation.md](./federation.md) federated configuration down and results up, with **no runtime
coupling**. Actions need one runtime edge: a parent must ask a child to run something. The
revision keeps every other property.

| federation.md (D68) | Now |
|---|---|
| No portal calls another at runtime | No portal *queries* another. A run is the one call that goes down, and only to a child that declared how (`federation.runner`) |
| Packages carry kinds, scorecards and policies | Packages carry actions too. A package action runs in the child that includes it |
| Waivers' approvals wait on M5 (FQ3) | Approvals exist: recorded on the run, by principal, with self-approval refused, and signed by the parent when they cross to a child |
| A child is named by its own manifest | A child is keyed by where it was found (its path, or its git URL), so no child can claim another's entity |
| Children are checkouts beside the parent | Children may also be listed by git URL (`federation.children`); Seikika keeps their clones current ([D01M86J769VGE6K5FJJQ76EP4AA](../decisions/D01M86J769VGE6K5FJJQ76EP4AA.md)) |
| Nothing implemented | Actions up, runs down and package actions are built (§7) |

### 5.2 The parent's view

The shortest parent lists its children by git URL, and nothing else
([examples/federated-actions/git-org](../../examples/federated-actions/git-org/seikika.yaml)):

```yaml
federation:
  children:
    - git: https://github.com/acme/alpha.git   # offered as portal:alpha
    - {git: ../repos/beta.git, branch: trunk, key: beta}
```

Seikika expands the list into what the longer form below declares by hand: a `federation`
connector over clones it keeps under the state directory, the `Portal` kind,
`federation.portals` and `runners.local.portals`. A served parent reads its children again
before it lists, previews or runs an action, and brings a child's clone to its origin branch
before the child previews or runs, so a key a child has just pinned and pushed counts on the next
request. A served parent signs with the key in the variable that `federation.signingKey` names, and
returns its public half as `approval_key`. Without it, `seikika run` in a checkout and a server in
`dev` mode keep a key at `<state>/served/<portal>/signing-key`, and any other server passes no
approvals on
([D01MAV7T41CK786NQKT4V1HWYZ7](../decisions/D01MAV7T41CK786NQKT4V1HWYZ7.md)).
`seikika run` in its checkout, or with `--url <server>`, prints the line to pin. A child that can't be read is listed as `unreadable` with its
error. In a child, an action on `kind: Portal` targets the repository's own portal, with no kind
to declare.

The longer form names the kind whose entities are its children. The federation connector finds
each child's manifest in sibling checkouts and reports it as a `portal` record, packages
included:

```yaml
# examples/federated-actions/org/seikika.yaml (abridged)
connectors:
  - name: children
    package: builtin:federation
    config: {root: .., portals: ["*/.seikika/seikika.yaml"]}
    records: [portal]
kinds:
  - name: Portal
    fields: {name: …, key: …, path: …, error: …, actions: {type: list, items: object}, runner: {type: object}}
    map:
    - from: children/portal
      id: "'portal:' + record.key"   # where the child was found, not what it calls itself
federation:
  portals: Portal
  runners:
    local: {portals: ["*"]}          # checkouts this server may run `seikika run` in
    # children with runner {type: ci} go to their own forge; see forges.md §4.1 for forges:
  signingKey: SEIKIKA_APPROVAL_KEY   # env var holding the Ed25519 seed that signs approvals
```

Every child action is then offered on the child's entity (`portal:beta`), with the parent's
permission (`can_run_actions` by default) and the child's input schema. The parent drops
`enumFrom`, because only the child can compute those options. The child validates them when it
previews. A child whose manifest fails validation offers nothing, and its record carries the
`error`; two children with one name are both offered, told apart by key, with a warning.

### 5.3 Trust rules

| # | Rule | Enforced by |
|---|---|---|
| T1 | **The parent owns how it reaches a child.** A child's `federation.runner` names only a type, a workflow and a ref (and, for the older `github-workflow`, a repository). The parent runs it only if its own settings allow it: `local` for checkouts whose key matches `runners.local.portals`; `ci` for the project the parent cloned the child from, on a forge it declares or a known host, matching that forge's `projects`, on the CI host the parent's entry for that forge names (admitted by that host's `projects`, with its endpoint and token) or else the forge's own CI with the forge's API and token ([forges.md](./forges.md) §4.3, §4.7, D01M87T16JRH53YV6VVWM8PH169); `github-workflow` for repositories matching `runners.github-workflow.repos`. A `ci` child naming `project`, `repo`, `api`, `url`, `token`, `forge`, `ci` or `via` is refused. Otherwise `409 runner-not-allowed` | `seikika serve` and `seikika run` in the parent |
| T2 | **Executors see only what they declare.** Every executor and child process starts with a cleared environment: a fixed base set (`PATH`, `HOME`, locale, proxies, git identity, `SEIKIKA_*` directories) plus the action's own `secrets`. A served parent's tokens never reach a child's command, including at preview | The executors (`clean_env`) |
| T3 | **The child previews.** A parent's preview is the child's preview, so blockers, effects and approvals are the child's | Both previews come from one `prepare` |
| T4 | **A repo portal holds no approvals of its own; a parent does, served or not.** An action with approvers ends `awaiting_approval` (exit 3) in a repository's checkout. A parent's checkout records the run in its state directory, takes `--approve`/`--reject` there under the rules of T6, and signs the grant with the key it keeps, the one a served parent uses (D01M86WAVQQXYF9DFHCP3G035MA) | `seikika run` |
| T5 | **A child accepts only approvals a parent signed.** On the last approval the parent signs a grant: parent, parent run, the child portal's name, action, action version, entity, inputs, effects hash, requester, approvers, and an expiry 600 s ahead (Ed25519). The child checks every field against its own name, its own preview and the key it pinned in `acceptApprovalsFrom: [{portal, key}]`; a grant that names no child, from a parent that predates the field, is checked without it (D01M99680QC7N3B29V16ZYKJJY8). A child that pins no key for this parent makes the parent's preview say so (`child-refuses-approvals`) before anyone approves | `seikika run --grant` in the child; the parent's preview |
| T6 | **Nobody approves their own run, an approver is a person, and each person approves once.** Each approval entry is a user, a group, or a list meaning any one of them. Principals compare without case. A group needs an authorization model to know its members; without one it can't be met, rather than meaning anyone. A served portal asks OpenFGA; a checkout evaluates the portal's model over its derived tuples, exactly for direct types (with nested groups and wildcards), `or`, computed relations and `from`, and refuses `and` and `but not` (D01M8727W7FEED6VVRY6MB3JFR3). In a federation the org portal decides approvals, so its model defines the groups once for every child. A served portal takes approvals only from an interactive sign-in (proxy or OIDC, D57): not a personal access token, and not MCP. A parent's checkout takes `--as` on trust, as a dev server on a loopback address does: whoever can use its state directory holds its signing key anyway. That suits one operator, a trial or a CI job that guards the state directory; a team approves through `seikika serve` with sign-in (D01M8727W7FEED6VVRY6MB3JFR3). A forge marked `identity: true` makes a checkout take who you are from your own token on it instead, refusing `--as` alone, and makes a dev server refuse to create, approve, reject or cancel runs (D01M87FMCVSQCQJMGDSN2MCTH5W, [forges.md](./forges.md) §4.6). A refused approval or rejection is recorded in the run's events (`approval_refused`, who and why) and changes nothing else | The run lifecycle, `seikika serve` (`not-an-approver`, `approval-needs-a-person`) and `seikika run` |
| T7 | **Review is a change's approval.** A `change` action's approvers approve by reviewing and merging its pull request, behind the repo's branch protection; the run waits as `proposed`, not `awaiting_approval` | `by_review` in the preview |
| T8 | **The child verifies, and only its own effect counts.** A federated run's verification is the child's, recorded as `{by: child portal, child_run, child}`. A change counts only once its commit is on the base (by ancestry or its `Seikika-Run` trailer). An observed postcondition with an already true or unknown baseline ends `unverified` | `recheck` |

A grant is spent when a child accepts it: presented again, it is refused (`already used`), so one approval starts one run ([threat model](./federation-threat-model.md) F2, D01M8XKPHC4GD3K6545AZ74WSGT). A child on an ephemeral CI runner keeps no record yet.

An approval binds what the approver saw: if the action's definition or its effects changed between
the request and the last approval, the run fails `preview_stale` instead of running the new
definition. The last approval moves the run out of `awaiting_approval` under one lock, so two
approvals can't start it twice and a cancel that was accepted always wins.

### 5.4 Runners

| Runner (child declares) | Parent allows with | How a parent dispatches | Credentials |
|---|---|---|---|
| `local` | `federation.runners.local.portals` (key globs) | `seikika run --portal <child> --parent-run <parent>/<id> [--grant <signed>] -- <action>` in the child's checkout | The checkout's own, in a cleared environment |
| `ci` (`workflow`, `ref`) | The forge the parent cloned the child from (`forges:`, or github.com and gitlab.com by default), and its `projects` | GitHub: `workflow_dispatch` as below. GitLab: a pipeline with the same six values as typed inputs, tracked by id, the child's `seikika-run.json` read from its `seikika` job ([forges.md](./forges.md) §4.4). The parent previews in its clone first, so the grant binds the child's effects | The forge token named in the parent's `forges:` entry; the pipeline's own job token and protected variables |
| `github-workflow` (`repo`, `workflow`, `ref`) | `federation.runners.github-workflow.repos`, `token`, `api` | `workflow_dispatch` of the child's workflow with `action`, `inputs`, `requested_by`, `seikika_run`, `parent_run` and `grant`; the workflow runs `seikika run` | The parent's dispatch token; the workflow's own `GITHUB_TOKEN`, environment secrets and OIDC behind its environment reviewers |

## 6. One action at every level

### 6.1 The definition

```yaml
# examples/federated-actions/repo/.seikika/seikika.yaml
actions:
  - name: set-owners
    kind: Repository
    scope: day2
    description: >-
      Make a team the owner of every path (writes CODEOWNERS directly;
      maintainers approve).
    inputs:
      type: object
      required: [team]
      properties: {team: {type: string, pattern: "^@[a-z0-9-]+/[a-z0-9-]+$"}}
    permission: can_run_actions          # OpenFGA relation on the target entity
    approval: "[['user:ann', 'user:bob']]" # CEL: each entry must approve; a list is any one of it
    executor:
      type: command                       # or change, github-workflow, gitlab-pipeline, in-image, http, webhook
      run: >-
        mkdir -p .github && printf '* %s\n' "$SEIKIKA_INPUT_TEAM" >
        .github/CODEOWNERS
    expect:
      postcondition: has(entity.codeowners) && inputs.team in entity.owners
      within: 30s
```

### 6.2 Executors

| Type | Runs | Preview | Ends at | Verified by |
|---|---|---|---|---|
| `command` | A command in the checkout, with `SEIKIKA_INPUT_*` | Seikika's, plus the command's own when `preview: true` (`SEIKIKA_PHASE=preview`) | Its exit | Re-reading the portal's facts |
| `change` | A command in a worktree of the remote's base; commits it to `seikika/<action>/<run>` with `Seikika-Run`, `Requested-By` and `Approved-By` trailers, and pushes (`land: push`: to the base). A run whose diffs differ from the confirmed preview fails before it commits | The files it would change, with their diffs | `proposed` (`land: push`: `succeeded` once seen) | The commit on the base (ancestry or trailer), each changed file's blob compared with the base (`verification.files`), then the postcondition at the base if one is declared |
| `change` with `land: push` | The same commit, pushed to the base itself once the approval rule is met; never forced, so a protected or moved base refuses it and the run fails | The same, plus `push branch:<base>` | `succeeded` or `failed` | The fetched base has the commit and every changed file as written (a hook that undoes the push is seen), then the postcondition if one is declared |
| `github-workflow` | `workflow_dispatch` asking for the run id (`return_run_details`), tracked by that id; without one, by the one run of that name on the dispatched ref created after the dispatch. `ci: <name>` takes the endpoint and token from a `github-actions` host ([forges.md](./forges.md) §4.7) | Seikika's | `dispatched`, then the workflow's conclusion, or `timed_out` past the deadline | The postcondition after a refresh |
| `gitlab-pipeline` | `POST /projects/:id/pipeline` on a declared or known GitLab, with the run's inputs as typed pipeline inputs plus `seikika_run`; tracked by the id GitLab returns. A refused pipeline (an input outside its `options`, invalid YAML) fails the run with GitLab's reason. `ci: <name>` takes the endpoint and token from a `gitlab-ci` host instead of `forge` | Seikika's | `dispatched`, then the pipeline's status (`manual` stays `dispatched`, with a note) | The postcondition after a refresh |
| `connector` | A `run` command to the portal connector that lists the action in `capabilities.actions` (D01M93WWPNRQ4ZACJ7HX61CPY54): through the hub in `serve`, one process per command in a checkout | The connector's, with a `plan` the confirmation covers, when it declares `preview: true`; otherwise Seikika's | Its `complete`; one with `tracks` stays `dispatched` until the tracked record's `data.state` ends | The postcondition after the `expect.refresh` scopes are refreshed |
| `webhook` | The `run` command POSTed to `url`; a 2xx is delivery only | Seikika's | Delivery | The postcondition, else `unverified` |
| `seikika` (federated) | The child's `seikika run` | The child's | The child's state | The child |

### 6.3 Lifecycle, tokens and records

- **States** are [action-runs.md](./action-runs.md) §2's, plus `proposed` for a change under
  review. A run is `succeeded` only when its effect was observed after the run: its postcondition
  was false in preview and held at a later snapshot, or, for a `change`, its commit is on the base.
  If preview cannot evaluate the condition, a later match leaves the action `unverified`.
  Older pending runs that omitted the baseline also lack this evidence. Use a presence guard
  only where absence means the condition is unmet. A change needs no
  postcondition, because its effect is its diff and the base shows it. A change that changes no
  files commits nothing and succeeds if the base, fetched again, is still the commit it ran on
  (D01M86J769VGE6K5FJJQ76EP4AA §14). Any other action with no
  postcondition ends `unverified`, never `succeeded`. A `land: push` change has no review, so its
  approval rule applies as written (T4: in a repo portal it waits for a parent's signed grant).
- **Preview and confirm.** A preview returns the effects, blockers, warnings, approvers and a
  confirm token, `ct_<issued>_<nonce>_<hash>`. The hash covers the action version, inputs,
  effects, the facts the preview read, the requester, the entity and a fresh nonce, so two
  previews never share a token, and the token lives for 600 seconds. A
  changed preview is `preview_stale`: CLI exit 1, HTTP `409 preview-stale`. A served portal
  spends each token once (`409 token-used`). Inputs are validated as JSON Schema (draft 2020-12),
  `pattern` included, plus `enumFrom`.
- **Exit codes** (CLI, in a checkout and with `--url`): 0 succeeded, proposed or dispatched; 1
  failed, stale, rejected or cancelled; 2 invalid inputs or refused; 3 awaiting approval; 4
  unverified (the executor finished, but nothing observed its effect).
- **Records.** Every run is a JSON record, carrying who requested it, through which surface, the
  approvals with notes, every state change with time and actor, the effects, the outputs and the
  verification. `seikika run` writes it to the state directory, and `seikika run --verify <id>`
  checks a waiting run again; it takes only a run id, never a file, and re-derives the executor
  from the manifest. `via` is `api`, `mcp` or `parent:<portal>/<run>`, set by the surface, never
  by the caller. A served portal writes every run change and spent token through to Postgres
  (`seikika.runs`, `seikika.spent_tokens`) or, without one, to `<state>/served/<portal>/runs`,
  and reads them back at start. Several instances can share one database: a run and its spent
  token are committed in one transaction, so a token admits one run, and each transition takes a
  Postgres advisory-lock lease on the run, so one owner writes it. A non-detached run whose
  executor a restart or a dead owner cut off is failed with its effect unknown by the next lease
  holder, never replayed; waiting runs are re-checked every 10 seconds. Durable step execution is
  out of core ([D01M938EYJJEDCA61SXAB3YS1F7](../decisions/D01M938EYJJEDCA61SXAB3YS1F7.md)): long, multi-step or retrying work belongs to a detached executor.

### 6.4 Interfaces

The CLI works on a checkout (repo or parent, no server) or, with `--url <server>`, on a served
portal through its REST API, with the same flags, output and exit codes. A parent's checkout
covers the whole loop, approvals included; a server adds sign-in, the UI, REST and MCP, and keeps
its runs apart from the checkout's. `--wait` follows a run
until it succeeds, fails or waits for a person. `seikika serve <portal> --detach` starts the
served portal in the background and returns once it is ready, printing the approval key its
children pin; `--stop` stops it.

| Need | CLI | REST (served) | MCP (served) |
|---|---|---|---|
| List | `seikika run` | `GET /v1/actions` | `list_actions` |
| Preview | `seikika run <action> -i k=v` | `POST /v1/actions/{name}/previews` | `preview_action` |
| Run | `--confirm <token>`, or `--yes` | `POST /v1/actions/{name}/runs` | `run_action` |
| Approve | `--approve <id>` / `--reject <id>`, in the parent's checkout or with `--url` (a repository's holds none, T4) | `POST /v1/runs/{id}/approvals`, interactive sign-in only (T6) | — (D57) |
| Check | `--verify <id>`, `--runs` | `GET /v1/runs/{id}`, `POST /v1/runs/{id}/verify`, `GET /v1/runs` | `get_run`, `list_runs` |
| Cancel | — | `POST /v1/runs/{id}/cancel` | — |

### 6.5 Testing an action before anyone runs it

An action's owners test it the way they test a scorecard: with cases in a test file the manifest
lists, run by `seikika test`. A case under `runs:` names the action, the requester (`as`), the
inputs, who approves (`approve`, in order) and, optionally, a push the origin refuses
(`rejectPush: <message>`). It expects a state (a run state, or `invalid`, `blocked`, `refused`),
the approvals that were refused, text in the error, and each file's content on the base (`null`:
absent). A case of a `command` action says `runCommand: true`, because its program runs for real and
only its checkout is a scratch copy. A file's `defaults` are the fields every case starts from: a case's own fields replace
them, and its `inputs` merge into theirs key by key (`null` leaves one out), so a case states only
what it varies. In round 4 of the actions benchmark the test files were the largest part of each
Seikika run, about 70 lines in each of three repositories, mostly the same action, requester,
inputs and approver restated per case.

Each case runs the same `prepare`, approval and `execute` code a served portal does, in a scratch
clone of the repository whose origin holds the base as it would be pushed: the working tree,
uncommitted edits included, committed through a scratch index on top of the remote's
`<remote>/<base>` (else the local branch, else nothing, in a repository with no commit yet). The
repository's own index and refs are untouched. Nothing reaches the real origin, no run is recorded and no audit entry is
written, so testing a refusal or a rejected push needs no live server, no throwaway runs in the
history and no hook on the real origin. A case may test `change` and `command` actions; a child's
action is tested in the child, and a postcondition is checked against the portal's fixtures. In
round 3 of the actions benchmark, every Seikika run spent about ten tool calls rehearsing those
refusals against the live org portal, where the vanilla arm spent one call on a scratch copy
(D01M86J769VGE6K5FJJQ76EP4AA §15).

## 7. What is built, and what is deferred

### 7.1 Acceptance

`scripts/m5-acceptance.sh` builds a local org with four repos (bare origins, checkouts and
reviewer clones), an org portal over them, and an org package vendored into each repo. It needs no
network and no Postgres.

| Step | Checks | Stories |
|---|---|---|
| 1 | A repo action: list, preview, confirm, observed | S1 |
| 2 | A stale token exits 1 (`preview_stale`); invalid inputs exit 2 | S1, S6 |
| 3 | A repo portal holds no approvals: exit 3, `awaiting_approval`, for a command and for a `land: push` change, which pushes nothing | S5 (T4) |
| 4 | A change is a pull request with the trailer; stays `proposed` until merged; then `succeeded`. A licence pushed to the base by hand does not complete another unmerged run | S2 (T7, T8) |
| 5 | The org offers every child's actions, packages included; a federated run is verified by the child | S6, S10 (T1, T8) |
| 6 | A fleet change: one org action, three pull requests, three verified runs | S3 |
| 7 | The served org: a child without a runner is refused; a child that pins no key is flagged before approval; a reused confirm token, the requester, someone not listed and a forged grant are refused; another maintainer's approval is signed, accepted by the child and verified; MCP offers no approval tool, and its run records `via: mcp`; concurrent approvals and cancels run a run at most once | S5, S6, S7 (T1, T5, T6) |
| 8 | `seikika run --url`: a `land: push` change waits for approval (exit 3) and pushes nothing; `--approve` by another maintainer lands it on the child's main, where the child observes it; the run is listed again after the server restarts | S5, S7 (T4, T6, T8) |
| 9 | An org portal that lists four children by git URL: the minimal repo's `seikika test` cases (approval, refusals, a rejected push) pass in a scratch copy and leave its origin unchanged; the children's actions are offered with no connector, kind or key declared; a request to a child that hasn't pinned the kept key is refused with the line to pin; once pinned and pushed, the minimal repo's action previews, waits for bob (the requester and carol refused), lands with its trailers and is recorded; a push the origin rejects fails with the origin's message | S5, S6, S7 (T5, T6, T8) |
| 10 | The same org portal with no server: its checkout prints the kept key, records a request (exit 3, naming `--approve`), refuses the requester and carol, signs bob's approval with the kept key so the child lands and verifies it, refuses a second approval of the finished run, and a rejected run lands nothing | S5, S6 (T4, T5, T6) |
| GitLab | `scripts/gitlab-acceptance.sh`, against GitLab CE in Docker: the same lifecycle on GitLab-hosted children and a bare repository in one org ([forges.md](./forges.md) §3, §6) | F1–F5, F7, F8 (T1, T5, T8) |
| Instances | `scripts/action-durability-acceptance.py`, run by `scripts/m2-acceptance.sh` against Postgres 16: two servers on one database admit a token once, settle concurrent approvals once, and fail an interrupted run with its effect unknown without replaying it | — (properties P10–P12 of v1-spec §11) |

### 7.2 Deferred, with the reason

| Item | Why not now |
|---|---|
| A `seikika run` GitHub Action for `runner: github-workflow` children | The dispatch is built and tested against a fake API; the composite action that receives it is next |
| A federated github-workflow run's verification | The parent sees the workflow's conclusion; the child's own verification needs the child's run record as a workflow artifact. On GitLab it is collected ([forges.md](./forges.md) §4.4); GitHub artifacts are zip archives |
| Fan-out in one command | A fleet change is one run per child (a loop); `--all` waits for a use beyond scripts |
| S8, S9, S11, S12 | §4 |
| Executor-aware cancel (review F17) | Cancelling a dispatched run sends the protocol's `cancel`, or cancels the workflow run or pipeline (built); it does not yet close the pull request or tell a federated child |
| `failed_after_effect` and compensation (F19) | A run whose executor succeeded but whose postcondition failed ends `failed`; the effect may have landed. The record keeps the outputs |
| Group approvals proved against OpenFGA in the acceptance script (F20) | The script runs in dev mode; group membership is unit-tested against the authorizer |
| Observing who merged a change (F21) | T7 trusts branch protection; reading the merger through the GitHub connector is next. A change command's side effects outside its diff are not reviewed |
| Idempotency keys across retries and a per-entity lease (F22) | A confirm token is single-use, which covers a retried request; concurrent runs of one action on one entity are allowed |
| Signed run records and a served audit journal (F11, F18) | `--verify` reads only the state directory by id; records are still unsigned files, and refusals are answered but not journaled |
| Temporary paths (F23) and identity canonicalisation beyond case (F24) | Low severity; tracked in [self-service-review.md](../self-service-review.md) |

## 8. Against the alternatives

The benchmark [experiments/actions-ab](../../experiments/actions-ab/README.md) measures this table
with agents. **Result (round 8, held-out task, [write-up](../../experiments/actions-ab/results/r8/README.md)):**
Seikika passes the pre-registered bar. All twelve runs, three per arm, delivered every
probe. Seikika's median lines to maintain were 241, against GitHub Actions 1330, Backstage 1882
and a vanilla app 952, each gap wider than both arms' spreads. Its tool calls (median 36) beat
Backstage's (81), and against GitHub Actions (52) and vanilla (20) the gap is inside the spread.
The calls carry the fit audit's label: Seikika's agents had a shipped skill tuned on earlier
rounds.

The table below is the designer's reading, not a result.

| Property | Seikika | GitHub Actions (`workflow_dispatch`) | Backstage scaffolder | A vanilla app |
|---|---|---|---|---|
| Definition lives in the repo | Yes (`.seikika/`) | Yes (`.github/workflows/`) | A `Template` entity in any registered location, if catalog rules allow it | Wherever it is written |
| Typed, validated inputs before any effect | JSON Schema, checked at preview | Typed inputs (string, choice, boolean, number, environment), no pattern | JSON Schema parameters | Hand-written |
| Preview of the effect | Every run, bound to a confirm token | None | Dry run for actions that support it | Hand-written |
| Approval, self-approval refused | Approvers in the action; requester refused | Environment reviewers, "prevent self-review" (repo settings) | Not built in | Hand-written |
| Done means observed | Postcondition over re-read facts | The job's exit status | The task's steps returning | Hand-written |
| One place for many repos | A parent portal reads children's actions | Per repo; reusable workflows share steps | One catalog of templates | Hand-written |
| Audit of who ran and approved | The run record | The run history | Task logs and audit events | Hand-written |
| Agents | MCP tools and CLI exit codes | `gh workflow run` | Actions Registry MCP (alpha) | Hand-written |

## 9. Open questions

| # | Question |
|---|---|
| FA1 | Should a parent be able to *restrict* a child's action (who may run it from the parent) beyond `federation.permission`? Today the parent's permission and the child's approval rule both apply |
| FA2 | Should a fleet change be one run with child runs, or N runs? N runs keeps each child's record whole; one run is easier to watch |
| FA3 | How does a repo portal take approvals from a person without a server? Today only a parent's signed grant carries them (T5) |
| FA5 | How does a child rotate the parent key it pins? Today the child edits `acceptApprovalsFrom`; a key list per parent would allow overlap |
| FA4 | Is the workspace connector the right way to find children in a large org, or should children push their `portal` record (federation.md option B)? |

## Sources

- Research brief, 2026-11-24, by an independent research agent: 13 product families read
  first-hand, with every claim tagged primary, secondary or inference. Its primary sources include:
  - Backstage `backstage/backstage` at `b3ed9690` (scaffolder actions, threat model, catalog rules,
    Actions Registry) and issues
    [#14416](https://github.com/backstage/backstage/issues/14416) and
    [#31361](https://github.com/backstage/backstage/issues/31361);
  - Port, Cortex and OpsLevel documentation on actions, backends, approvals and run status;
  - GitHub's [workflow dispatch run ids changelog](https://github.blog/changelog/2026-02-19-workflow-dispatch-api-now-returns-run-ids/),
    [workflow syntax](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax)
    and [environments](https://docs.github.com/en/actions/reference/workflows-and-actions/deployments-and-environments);
  - Spotify Portal's Fleetshift documentation; copier, cruft, projen and Nx documentation;
  - DX's [self-service overview](https://docs.getdx.com/self-service/overview/),
    [example workflows](https://docs.getdx.com/self-service/examples/),
    [`workflows.create`](https://docs.getdx.com/webapi/methods/workflows.create/) and
    [Fabric start guide](https://docs.getdx.com/fabric-start-guide/), read 2026-11-24 (added
    after the brief: primary);
  - DORA's [platform engineering capability](https://dora.dev/capabilities/platform-engineering/);
    Team Topologies key concepts; Parnas (1972); Conway (1968); Vogels (2006).
- Seikika: [federation.md](./federation.md), [action-runs.md](./action-runs.md),
  [action-entities.md](./action-entities.md), [packages.md](./packages.md),
  [repo-portals.md](./repo-portals.md), D49, D64, D68, D89.
