# Notifications and GitHub Integration for Service Teams

*Status: design. Addresses red-team gap A3 (nobody hears about scorecards). Scope: **GitHub-native
channels, email and webhooks. Slack and Teams are out of scope for now.** The webhook channel lets
customers bridge to anything themselves.
**Built: the portal's inbox ([§8](#8-the-inbox-as-built)).** The rest of this document is design.
Related: [sdlc.md](./sdlc.md) (Actions for the portal repo), [dashboards.md](./dashboards.md) (reports),
[meta-catalog.md](./meta-catalog.md) (routing data problems to connector owners).*

There are two halves:
1. **The portal reaches teams where they work.** The Seikika GitHub App posts issues, check runs and
   fix PRs.
2. **Teams' own CI talks to the portal.** Seikika ships GitHub Actions for service repos.

---

## 1. Principles

1. **Route by ownership, through the graph.** Recipients are resolved from the catalog:
   entity → owner group → the group's channels. Fallback: parent group, then portal owner.
2. **Route to the right owner for the problem.** A stale fact is the *connector owner's* problem, not
   the service team's. A confusing rule is the *rule owner's* problem. The meta-catalog makes this
   possible ([meta-catalog.md](./meta-catalog.md) §6).
3. **Living documents over streams.** Following Renovate's Dependency Dashboard, keep one issue per
   repo, updated in place and closed when green, instead of a new issue per event.
4. **Actionable or silent.** Every notification carries the fix text, a remediation action and an
   `explain` link. If there is nothing to do, nothing is sent.
5. **Budgets and previews.** Each team has a daily notification budget, deduplication keys and digest
   windows. `seikika plan` estimates notification volume before a change ships, e.g. "this rule would
   open 214 issues", with a gate (§5).
6. **Defined in code, opt-in rollout.** Policies are code. Each channel starts in `shadow` mode (log
   what would be sent), then `pilot` (allowlisted teams), then `on`.

## 2. Events that can notify

| Event | Default recipient | Default channel |
|---|---|---|
| Entity drops a scorecard level / rule newly failing | Entity owner | Repo dashboard issue (living) |
| Initiative assigned / deadline approaching / overdue | Entity owners in scope | Initiative tracking issue + email digest |
| Fix PR available (remediation action) | Entity owner | PR in the repo (Dependabot-style) |
| Action needs approval | Approvers (`ListUsers(run, can_approve)`) | Email + portal inbox; GitHub Environments when the executor is a workflow |
| Action run finished/failed | Requester (human or agent) | Portal inbox / MCP inbox; email if requested |
| Unmatched / ambiguous identity proposal | Candidate entity owners | Repo dashboard issue section |
| Connector stale / failing / permission probe red | **Connector owner** | Issue in the portal repo + email |
| Rule outcomes `unknown` because of stale data | **Connector owner** (not the service team) | Same as above |
| Entity TTL expiring | Entity owner / requester | Email + dashboard issue |
| Ownership gap (owner team dissolved, unverified ownership) | Parent group / portal owner | Portal-repo issue + email digest |

## 3. GitHub channel (via the Seikika GitHub App)

The App is installed org-wide with least-privilege permissions per feature: issues, checks, pull
requests, contents for fix PRs only, and members (read).

### 3.1 Living "Seikika Dashboard" issue per repo
- One issue per repo with a deterministic title and a hidden marker. It is created on first actionable
  finding and **edited in place** after that.
- Sections:
  - the scorecard status of the repo's entities
  - failing rules with fix text
  - open initiatives with deadlines
  - identity proposals
  - expiring TTLs
- **Checkboxes trigger actions** (as in Renovate): `- [ ] Open a fix PR for "has runbook"` runs the
  remediation action, and `- [ ] Snooze 30 days` opens a waiver PR.
- Closed automatically when everything is green; reopened on regression.
- Mentions only the owner team (`@acme/payments`) and only on *transitions*, never on every edit.

### 3.2 Check runs on pull requests (shift-left)
- "Seikika / scorecards" shows the **score delta caused by this PR**: entity fragments and facts are
  computed for the PR head (via the `seikika/scorecard-check` Action, §4) and evaluated by the portal
  read-only.
- Annotations point at the offending lines in `catalog-info.yaml`, `CODEOWNERS`, OpenAPI files and so
  on.
- **Optional enforcement** in code, e.g. `require: { tier: ["0","1"], minLevel: "bronze" }`. The check
  then fails, and branch protection can require it.

### 3.3 Fix PRs
- Remediation actions can open PRs in the style of Dependabot and Renovate: grouped, rate-limited,
  labelled `seikika`, with the rule's explanation in the body, and auto-closed when obsolete.

### 3.4 Initiative tracking
- One tracking issue per initiative per owner team, with a GitHub **sub-issue** per affected entity,
  deadline in the title, and progress updated in place.

### 3.5 Approvals through GitHub
- When an action's executor is a GitHub workflow, approval can be delegated to **GitHub Environments
  required reviewers**, so approvals happen where engineers already are. The portal mirrors the state
  into the run.

## 4. GitHub Actions for service repos (user SDLC, layer 3)

These are thin wrappers over the `seikika` CLI, so GitLab CI and others get the same features. They
authenticate with **GitHub OIDC**, with no long-lived secrets. The portal trusts GitHub's OIDC issuer
and maps the `repository` claim to a *repo principal* that can only act on entities linked to that
repo.

| Action | What it does |
|---|---|
| `seikika/validate-catalog` | Validates `catalog-info.yaml` against the portal's generated JSON Schemas (fetched once and cached); annotates errors |
| `seikika/scorecard-check` | Sends the PR head's fragments and facts to the portal for a **read-only what-if evaluation**; posts the check run and a sticky PR comment with the delta |
| `seikika/push` | Pushes facts, docs, OpenAPI/AsyncAPI specs, SBOMs, test and coverage results and deploy events to the portal via the connector protocol's push transport |
| `seikika/context` | Fetches the **context pack** for the PR's entity (owners, dependencies, failing rules, standards), writes it to the job summary, and exposes it as an output for AI review agents in the same workflow |
| `seikika/run-action` | Triggers a portal action (with dry-run) from a workflow, e.g. "register deployment", "request prod access" |
| `seikika/publish-docs` | Publishes rendered docs and the entity link to the knowledge pipeline on merge |

Example service-repo workflow:

```yaml
name: seikika
on: [pull_request, push]
permissions: { id-token: write, contents: read, checks: write, pull-requests: write }
jobs:
  seikika:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v5
      - uses: seikika/validate-catalog@v1
        with: { portal: https://portal.acme.dev }
      - uses: seikika/push@v1
        if: github.event_name == 'push'
        with: { portal: https://portal.acme.dev, facts: coverage.json, openapi: api/openapi.yaml }
      - uses: seikika/scorecard-check@v1
        if: github.event_name == 'pull_request'
        with: { portal: https://portal.acme.dev }
```

## 5. Notification policy in code

```ts
new seikika.NotificationPolicy("default", {
  owner: "group:default/platform",
  mode: "pilot", pilotTeams: ["group:default/payments", "group:default/search"],   // shadow | pilot | on
  channels: {
    github: { app: seikika.env("SEIKIKA_GITHUB_APP_ID"), dashboardIssue: true, prChecks: true, fixPRs: { maxOpenPerRepo: 3 } },
    email:  { smtp: seikika.env("SMTP_URL"), digest: "weekly" },
    webhook:{ url: seikika.env("NOTIFY_WEBHOOK"), format: "cloudevents" },
  },
  budgets: { perTeamPerDay: 5, dedupWindow: "7d" },
  gates:   { maxNewIssuesPerPlan: 50 },   // plan fails unless acknowledged by the policy owner
});

// Groups declare where they want to be reached
// catalog-info.yaml (Group): spec.notify: { github: "@acme/payments", repo: "acme/payments-api", email: "payments@acme.dev" }
```

**Channel contract:** every notification is a typed event (CloudEvents envelope) with a dedup key,
recipients, severity, actions and an `explain` URL. Channels are adapters. This keeps Slack or Teams
a later adapter rather than a redesign.

## 6. Agents

- Every principal, human or agent, has an **inbox**, exposed as the MCP tool `list_notifications`
  ([§8](#8-the-inbox-as-built)). An agent working on a repo sees the same actionable items the team sees.
- Agent-requested runs report completion to the agent's inbox, and to the human it acts for if that
  human opted in.

## 7. Phasing

| Phase | Scope |
|---|---|
| 1 | Inbox and routing by ownership (built, §8); event model, email channel, `shadow` mode, `validate-catalog` + `push` Actions with OIDC |
| 2 | GitHub App: living dashboard issue, PR check runs, `scorecard-check`, notification-volume estimate + gate in `plan` |
| 3 | Fix PRs, initiative tracking issues with sub-issues, approvals via GitHub Environments, `run-action` |
| 4 | `context` Action, digests rendered from report templates, webhook (CloudEvents) channel GA |

## 8. The inbox as built

This section is about the box: the server stores, routes and shows notifications. Tools decide what
to say ([D01MAP58HX5Q514SG6C4QXXJR30](../decisions/D01MAP58HX5Q514SG6C4QXXJR30.md)).

### 8.1 What sends

| Sender | Notification | Reaches |
|---|---|---|
| An action run that waits for approval | "`restart` on `service:web` needs your approval" | Whoever can still approve: the pending approvers, without the requester and those who approved. It goes when the run moves on |
| An action run that ended | Succeeded, failed, timed out, rejected, cancelled, or finished without verification | The requester, unless they cancelled it themselves |
| A campaign with `reminders` | "Services to silver: due by 2026-12-31", and what the reader still has to do ([campaigns.md](./campaigns.md) §3.5) | The owners of what falls short |
| A portal administrator | An announcement (§8.6) | `everyone` |
| A connector with `notify: true` in the manifest | Its own title, text, severity, topic and link, in a [`notification` message](../../extensions/connectors/v1.md#notifications) | `user:<id>`, `group:<id>`, `owner` (the default) or `everyone` |

An external system sends as a remote connector: it posts the message to `/v1/ingest` with its
connector token.

### 8.2 Stored once, addressed, resolved when read

A notification is one row, identified by portal, sender and the sender's own key. It holds
addresses. Nothing is copied per person.

| Property | How it holds |
|---|---|
| Nothing is sent twice | The row's id is a digest of portal, sender and key. A retry, a resent batch or a second instance writes the same row. An unchanged message changes nothing |
| An overtaken instance changes nothing | A connector's notifications are stored only while the instance that took them still leads connector control, as its records are. One that wakes after a takeover cannot put an older message over a newer one |
| A changed message is new | The row gets the next revision, and a reader's mark covers only the revision they saw. A change of recipients alone notifies nobody again |
| A run and its notifications agree | With Postgres they commit in one transaction, under the run's lease. Without a database the inbox file follows the run's file, and startup repairs a gap |
| People see only what they may view | Each read checks `can_view` on the entity against the current snapshot, and leaves out an entity that is not in the catalog. Losing access removes the notification, also when it names the person. A requester always sees how their own run ended, as `GET /v1/runs/{id}` allows |
| Groups and owners are current | Membership and ownership are resolved on each read, nested groups included |
| "Mark all as read" covers no surprise | Writers hold one lock until they commit, so revisions become visible in order. Marking applies through the newest revision the reader was shown |

Without an authorization model nobody is known to be in a group, so an approval that waits on a
group is shown to nobody. The run page treats it the same way.

### 8.3 Untrusted text

A connector's text can come from anyone who can write in the system it reads.

- The server removes control characters and characters that reorder text. The schema limits lengths.
- The UI renders plain text, shows the sender's name, and labels a link with its host. A link must be
  `http` or `https` and carry no user name or password.
- Only the portal sets `event` and `run`, so a connector cannot imitate an approval request.
- The MCP tool quotes titles and bodies, and its description tells an agent to read them as
  information.
- One refused message rejects its batch with 422 before anything is stored.

### 8.4 Limits

The inbox keeps a notification for 90 days, and an approval request for as long as it waits. It keeps
the newest 2,000 per connector. The unread count stops at 100. The page asks for the count every 30
seconds while it is visible.

During a rolling upgrade from a version without the inbox, an old instance that settles a run leaves
the approval request in place. Its link opens the run, which shows the decision.

### 8.5 Compared with Backstage

| Capability | Backstage notifications | Seikika's inbox |
|---|---|---|
| Address users, groups, an entity's owner, everyone | Yes | Yes |
| Read and unread, severity, topic, link, update in place | Yes | Yes |
| External systems can send | Yes, with a service token | Yes, with a connector token |
| Hidden from people who may not view the entity | Documentation read does not describe it | Yes, on each read |
| Approval requests and run results without setup | Through a template step or a plugin | Yes |
| Push to the open page | Yes, with the signals plugin | No, it polls |
| Per-person settings | Yes | Mute a sender, turn email off (§9) |
| Saved notifications | Yes | No |
| Announcements with a banner | Through the community's Announcements plugin | Yes (§8.6), without categories, a schedule or a page of their own |
| Email and Slack | Yes, as processors | Email, a Slack incoming webhook and a signed webhook (§9). No Slack app |

### 8.6 Announcements

A portal administrator writes one on the notifications page or with `POST /v1/announcements`
([D01MAR58W2J9DMQ1Y4KE8GQ3B1B](../decisions/D01MAR58W2J9DMQ1Y4KE8GQ3B1B.md)). It is a notification to `everyone` with a title, and optionally a text, a
link and an end.

- Everyone who can sign in sees it. It is about no entity, so no entity's permission applies.
- The newest one that a reader has not read is a banner on each page. Dismissing it marks it as read.
- After its end the banner goes, and the announcement stays in the inbox.
- `DELETE /v1/announcements/{id}` takes it back from every inbox. The id leads only to
  announcements, so an administrator cannot remove an approval request with it.
- It is not emailed, as nothing to `everyone` is. A webhook with the right severity carries it.

## 9. Outside the portal

This section is about the box: the server carries a notification to a person's mailbox or to another
system ([D01MAP8Q8W4SFN23K5W7HQYB1HZ](../decisions/D01MAP8Q8W4SFN23K5W7HQYB1HZ.md)). It needs
Postgres.

```yaml
notifications:
  email:
    from: Portal <portal@acme.example>
    server: smtps://mail.acme.example
    username: portal
    password: ${secret:mail-password}
    severity: high # the least that is emailed; high is the default
  webhooks:
    - {name: events, url: "${secret:events-url}", secret: "${secret:events-key}", inbox: user:events-bot}
    - {name: chat, url: "${secret:chat-url}", format: slack, inbox: user:chat-bot, severity: high}
```

### 9.1 Who is sent what

- **Email** goes to each person a notification reaches, at the `email` of their catalog User. An
  address that two users share is not used, as in sign-in. A notification to `everyone` is not emailed.
- **A webhook receives one catalog user's inbox.** An operator gives that user the groups and
  permissions the channel should have. A chat room then sees what its user may see, and no separate
  routing or permission model exists.
- Only the title, severity, entity, sender and a link to the portal leave it. The body and a
  connector's own link stay, because a message that left cannot be hidden from someone who loses
  access later.
- The portal checks again just before sending: the same revision must be in the person's inbox now,
  unread, and its sender not muted. The answers count only if that snapshot is still the published
  one.
- A person can mute a connector and turn email off. What a muted sender sends stays under All. The
  portal's own notifications cannot be muted.

### 9.2 Once, across instances

Each channel keeps a cursor over revisions. A notification rests for 15 seconds before it is queued.
By then the catalog it arrived with is published, and one that its sender withdraws at once is not
sent. An instance queues what is new and moves the cursor in one
transaction, and that transaction fails if another instance moved it first. Each message to one
person on one channel is one row, claimed for three minutes by one instance. An instance works on
each channel separately, so a receiver that does not answer delays no other channel. A row outlives
its notification by up to two days. Otherwise withdrawing messages would reset the hourly limits.

| What happens | What the portal does |
|---|---|
| The receiver certainly did not take it (no connection, 408, 429, 503, an SMTP 4xx) | Tries again after 1 minute, 5 minutes, 30 minutes, 2 hours and 5 hours, or later if the receiver asks |
| The receiver refuses it (another 4xx, a redirect, an SMTP 5xx) | Records it as failed |
| Nobody knows (the instance died, the connection broke, another 5xx) | Repeats a signed webhook with the same `webhook-id`, so the receiver can drop a repeat. Does not repeat email or Slack, which cannot tell. Records the result as unknown |
| An instance is asked to stop | It claims nothing more and finishes what it is sending, within the shutdown grace |

The inbox still holds a notification that failed to leave. A person is sent about 20 emails an hour at most
and a webhook about 120 requests. A new channel starts with what is sent from then on, and nothing older
than a day is sent.

### 9.3 Where a request may go

A webhook must not become a way into the network the portal runs in.

- The address must use https. Every address its name resolves to must be public. The request goes to
  exactly the addresses that were checked, so a second lookup cannot change them.
- Redirects are not followed, no proxy is used, and the receiver's answer is not read.
- `SEIKIKA_NOTIFY_INTERNAL=hooks.internal:8443` allows single internal receivers, also over http. It
  is a deployment setting, so a manifest change alone cannot open the network. Link-local addresses,
  where cloud providers hand out credentials, are never allowed.
- The operator names the mail server, which is often internal. It is not restricted. A connection to
  another machine must use TLS.

A portal that reaches the internet only through a proxy cannot send webhooks.

### 9.4 Signature and text

A `json` request follows [Standard Webhooks](https://github.com/standard-webhooks/standard-webhooks/blob/main/spec/standard-webhooks.md):
`webhook-id`, `webhook-timestamp` and `webhook-signature`, an HMAC-SHA256 of the three parts, so a
receiver can use an existing library. The `slack` format escapes `&`, `<` and `>`, so a title cannot
mention a channel or disguise a link. An email is plain text and says that it was generated.

Operators see each channel's last day under **Operations**: counts and the newest problem, without
people, addresses or secrets.

### 9.5 Limits

Email went through Postfix and the `slack` format through Mattermost, not through a hosted mail provider
or Slack ([integration evidence](./integration-evidence.md)).

Who a group or an owner is gets decided when the notification is queued. A portal that takes longer
than 15 seconds to publish a new entity can miss its owners outside the portal, not in the inbox.
Adding a recipient to an unchanged message shows it in their inbox and sends nothing. Email finds
group members through the published `group` relations, so a model that computes membership in another
way emails only people named directly.

## Sources

- [Standard Webhooks specification](https://github.com/standard-webhooks/standard-webhooks/blob/main/spec/standard-webhooks.md)

- [Backstage notifications](https://github.com/backstage/backstage/blob/master/docs/notifications/index.md),
  [usage](https://github.com/backstage/backstage/blob/master/docs/notifications/usage.md) and
  [processors](https://github.com/backstage/backstage/blob/master/docs/notifications/processors.md)
- [Renovate Dependency Dashboard](https://docs.renovatebot.com/key-concepts/dashboard)
- [Datadog: service ownership best practices](https://datadoghq.com/blog/service-ownership-best-practices-datadog)
- [OpsLevel check ownership](https://docs.opslevel.com/docs/checks-and-filters)
