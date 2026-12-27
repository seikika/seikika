# Federation Threat Model

*Status: assessed, and the top four findings patched (D01M8XKPHC4GD3K6545AZ74WSGT). This
document is about the box: how Seikika carries publications, credentials and approvals between
portals. It adds no tool.*

## 1. Conclusion

Federation's weakest point was the edge where a parent consumes what a child publishes. The
parent treated a child's publication as trusted input, and OWASP lists that as API10:2023,
*Unsafe Consumption of APIs*. Four findings rated 6 or higher on a 9-point scale, and each was
shown exploitable against the code before it was patched:

| # | Finding | Before | After |
|---|---|---|---|
| F1 | A child's publication made every read of its parent expensive, 304s included | One 14 MB publication: the parent's conditional reads fell from 28,237 to 9.5 per second, p50 0.13 ms → 411 ms | 36,216 per second, p50 0.09 ms |
| F2 | One approval could start a child's action again and again | A signed grant presented twice ran a non-idempotent command twice, and so did the same grant re-spelled with upper-case hex (found in review) | The second presentation, however spelled, is refused (`already used`) |
| F3 | A source's `token` could name the server's own credentials | A served parent sent its `SEIKIKA_PATS` to the child as `Authorization: Bearer …` | `seikika validate` refuses it, and the fetch refuses a token again |
| F4 | A failing child wrote the parent's error message | 1,048,668 bytes of child text, with a phishing URL, became the source's `error`. A git remote's `remote:` line did the same (found in review) | Only a code-shaped problem code (`token-expired`) is kept, the token expiry only as an instant, and a process's own first line, never a remote's, cut to 200 characters |

The model rests on the controls that were already in place, for example:
- **Audience checks:** every route that serves a child checks the parent's audience.
- **Token handling:** a bearer token never follows a redirect, travels over plain HTTP or
  appears in an error message.
- **Git transport:** git calls end their options before the repository and ref.
- **The UI:** it escapes child text, allows only http(s) links and refuses prototype keys.
- **Approvals:** signed approvals bind the run they approve.

What remains is listed in §7. In short:
- A child on an ephemeral CI runner can't remember a grant it has used.
- A grant names no child.
- Manifest authors and the state directory are trusted, as integrators are in Backstage's
  threat model.

## 2. Method

The model follows Shostack's four questions, which OWASP's threat modeling project adopts as
its starting point:
- *What are we working on?* (§3)
- *What can go wrong?* (§4, STRIDE per trust boundary)
- *What are we going to do about it?* (§5, §6)
- *Did we do a good job?* (§6 evidence, §7)

Each threat is rated **likelihood × impact**, each from 1 to 3:

| Score | Likelihood (who can do it) | Impact (what it costs) |
|---|---|---|
| 1 | Needs the server's host, the state directory or an operator's mistake | A wrong label or a delay, recoverable without an operator |
| 2 | Needs a privileged change (a reviewed manifest edit) or a narrow position (repo write access, a window of minutes) | One source or one action affected, or an operator must step in |
| 3 | Any child, any member of the org, or anyone who can read the parent | The parent unusable, credentials disclosed, or a privileged action run without approval |

A score of 6 or more is a top risk and is patched. For each top risk, an exploit test was
written first and seen failing against the unpatched code, then the patch made it pass (§6).

## 3. What we're working on

### 3.1 Data flows

```
 viewers, agents, grandparents             parent portal                   children
 ───────────────────────────── B3 ─▶ ┌───────────────────────────┐ ◀─ B1 ── publications (path, git,
  GET /v1/views/report[/children]    │ sources, audience, ETag,  │         url, command; org repos)
  with a PAT, OIDC, IAP or a scoped  │ remembered publications,  │ ── B2 ─▶ read tokens, git fetches,
  report:read token                  │ approvals, signing key    │          commands with env
                                     └───────────────────────────┘ ── B4 ─▶ runs down: --grant,
                                         state dir (B6)                     workflow_dispatch inputs
```

| Boundary | Crosses it | Built in |
|---|---|---|
| **B1** child → parent | A child's report publication, its HTTP status, problem code and headers | [federated-storage.md](./federated-storage.md) §5, §7 |
| **B2** parent → child | The parent's read token, git fetches, command sources and their environment | federated-storage.md §5 |
| **B3** viewer → parent | Report reads under the parent's audiences, scoped tokens, conditional reads | federated-storage.md §6, D01M8X0H9P09W6332VHGZZ5RQXN |
| **B4** parent → child runs | A dispatch, its signed approval grant, the child's run | [federated-actions.md](./federated-actions.md) §5.3 |
| **B5** org repository → org portal | Each repository's published report, read from its default branch | [federation.md](./federation.md) |
| **B6** state at rest | Remembered publications, run records, the approval signing key of a checkout or a `dev` server | federated-storage.md §8, federated-actions.md §5.2 |

### 3.2 Assets

- The parent's availability to its viewers and to the portals above it.
- The parent's credentials:
  - its personal access tokens (`SEIKIKA_PATS`, stored hashes);
  - connector tokens;
  - the database URL;
  - the approval signing key;
  - each source's read token.
- The confidentiality of each source, which the child's ceiling and the parent's audience
  decide together.
- The integrity of approvals: one approval, one run, of exactly what the approver saw.
- The truth of what the parent says about a source: status, error, freshness and expiry.

### 3.3 Actors and trust

| Actor | Trust | Why |
|---|---|---|
| Operator, manifest author | Trusted | They configure the server and its environment; a manifest can already run commands and connectors. Like Backstage's integrators, they hold the host |
| Child portal (team, repo) | **Partly trusted** | Authoritative about its own data, and nothing else. A child may be careless, compromised or hostile |
| Org member with a repository | Partly trusted | Can publish a report on any repository they create |
| Viewer of the parent | Partly trusted | Sees what the parent's audience allows |
| Holder of a leaked reader token | Untrusted | Should read one report and nothing more |
| Person who can see or start a child's runner | Partly trusted | Can read workflow inputs or run `seikika run`, but is not an approver |
| Network attacker | Untrusted | TLS is assumed for anything but loopback |

## 4. What can go wrong

STRIDE: **S**poofing, **T**ampering, **R**epudiation, **I**nformation disclosure, **D**enial of
service, **E**levation of privilege. *L*, *I* and *R* are likelihood, impact and risk.

### 4.1 B1: child → parent

| ID | Threat | STRIDE | Controls before this assessment | L | I | R | Outcome |
|---|---|---|---|---|---|---|---|
| T1 | A publication full of decisions makes every parent read walk it again, conditional reads included | D | 16 MiB cap per publication | 3 | 3 | **9** | **F1, patched** |
| T2 | A failing child's problem code, or its token-expiry header, becomes the parent's own words on the source: unbounded, and repeated on every read | S, D | none | 3 | 2 | **6** | **F4, patched** |
| T3 | A child's entities, aliases or nested sources shadow the parent's or a sibling's | S, T | ids namespaced by source path; aliases only from an ancestor; `sourceTree` rows rebased into the child's subtree; child actions removed | 2 | 2 | 4 | Mitigated |
| T4 | Child text or links run script in the parent's origin (UI or offline HTML) | T, E | Vue escaping; external links only `http(s)`; `<` escaped in the embedded JSON (tested); prototype keys refused | 2 | 3 | 6 | Mitigated; checked by reading the sinks, no exploit found |
| T5 | A child claims fresh data it doesn't have (`asOf` now, or in the future) | S | the parent also requires a recent confirmation | 2 | 1 | 2 | Accepted: freshness of a child's data is the child's claim. Refusing a future `asOf` would not stop a child that claims "now" |
| T6 | A child jumps its input version (`u64::MAX`) and every later publication of that epoch is refused, across restarts | D | a new epoch is a reset | 1 | 2 | 2 | Accepted; recover by a new epoch, or by deleting the remembered file (§7) |
| T7 | Oversized or deeply nested JSON | D | 16 MiB cap, JSON depth 128, 15 s HTTP and 60 s command timeouts | 2 | 2 | 4 | Mitigated |

### 4.2 B2: parent → child

| ID | Threat | STRIDE | Controls before | L | I | R | Outcome |
|---|---|---|---|---|---|---|---|
| T8 | A source's `token` (or a command's `env`) names one of the server's own credentials and sends it to a host the manifest picks | I, E | none | 2 | 3 | **6** | **F3, patched** |
| T9 | The read token follows a redirect, leaks in an error, or crosses the network in the clear | I | no redirects; URLs stripped from errors; credentials in a URL refused; plain HTTP refused off loopback | 1 | 3 | 3 | Mitigated |
| T10 | A git ref or URL injects an option | E | `--` before the repository, `--end-of-options`, refs starting with `-` refused | 1 | 3 | 3 | Mitigated |
| T11 | A command source runs code | E | operator-authored; cleared environment; own process group, killed with the read | 1 | 3 | 3 | Accepted: the manifest is privileged configuration |
| T12 | A slow child holds a refresh slot | D | 15 s and 60 s limits; eight reads at a time | 2 | 1 | 2 | Accepted |

### 4.3 B3: viewer → parent

| ID | Threat | STRIDE | Controls before | L | I | R | Outcome |
|---|---|---|---|---|---|---|---|
| T13 | A viewer reads a source outside their audience through another route (`/children/{key}`, summaries, MCP, the UI) | I | the audience is checked on every route; MCP serves no publications | 2 | 3 | 6 | Mitigated; verified by the acceptance cases (`a child outside erin's audience is 404`) |
| T14 | A shared cache serves one viewer's report to another, or an ETag reveals another viewer's view | I | `Cache-Control: private, no-store`; the ETag hashes the viewer and their access | 1 | 3 | 3 | Mitigated |
| T15 | A leaked reader token reads or writes more than the report | E | `report:read` scope and expiry | 2 | 2 | 4 | Mitigated (D01M8X0H9P09W6332VHGZZ5RQXN) |
| T16 | An outage of the token store reads as a revocation, and a parent withdraws a publication | D | 503 `credentials-unavailable` | 2 | 2 | 4 | Mitigated |

### 4.4 B4: runs down

| ID | Threat | STRIDE | Controls before | L | I | R | Outcome |
|---|---|---|---|---|---|---|---|
| T17 | A grant, seen in a workflow's inputs or a command line, is presented again before it expires: one approval, many runs | E, R | Ed25519 signature; binding to the run, action version, entity, inputs, effects and requester; 600 s expiry | 2 | 3 | **6** | **F2, patched** for checkouts and `local` runners; residual on ephemeral CI runners (§7) |
| T18 | A forged grant, or a requester approving their own run | S, E | pinned key; T6 approval rules (tested in M5 acceptance) | 1 | 3 | 3 | Mitigated |
| T19 | A grant for one child is accepted by another that pins the same parent key | S | every bound field must match the other child's own preview; the grant names the child portal (D01M99680QC7N3B29V16ZYKJJY8) | 1 | 3 | 3 | Narrowed: children with the same `portal.name` still accept each other's grants (§7) |
| T20 | A child's command sees the parent's credentials | E | cleared environment; runners the parent allows | 1 | 3 | 3 | Mitigated |

### 4.5 B5 and B6: org repositories and state at rest

| ID | Threat | STRIDE | Controls before | L | I | R | Outcome |
|---|---|---|---|---|---|---|---|
| T21 | A repository's large report makes every org portal read copy and walk it | D | 8 MiB cap per committed report | 3 | 2 | **6** | **F1, patched**: the ETag path borrows each repository's report and shares the rollup |
| T22 | A repository publishes a report that claims anything | S | keyed and labelled by the repository it came from | 3 | 1 | 3 | Accepted, by design |
| T23 | A remembered publication is planted or edited | T | 0600 files in a 0700 directory; digest; source identity; pinned digest | 1 | 2 | 2 | Accepted: the state directory is trusted |
| T24 | The approval signing key is read from the state directory | S, E | a shared server takes the key from a variable and keeps none (D01MAV7T41CK786NQKT4V1HWYZ7); `seikika run` in a checkout and `dev` mode keep one | 1 | 3 | 3 | Accepted for a checkout and `dev` mode, where a caller says who they are |

## 5. Top risk areas

1. **Availability under child-controlled input** (T1, T2, T21). A parent is shared by every
   viewer and every portal above it. Its read cost must depend on its own work, not on what a
   child chose to publish.
2. **Approval integrity across the runs-down edge** (T17, T19). An approval is spent once, on
   the child that was approved.
3. **The parent's credential boundary** (T8, T9). A source sends its own token, never the
   server's.
4. **Who speaks for the parent** (T2, T4). A child's words are labelled as the child's. The
   parent's own fields (status, error, expiry) carry only values the parent can check.

## 6. Resolutions

Each exploit test was run against the unpatched code first, and failed as shown.

| Finding | Exploit test | Red (before the patch) | Patch |
|---|---|---|---|
| F1 | `report::etag::tests::a_conditional_read_does_not_walk_an_unchanged_child_again` and `key_tests`, plus the load probe below | `each conditional read walked the child's decisions again: left 3, right 0` | The decision rollup is computed once per distinct input and reused (`ReportPublications::rollup`, 64 entries). The key holds the snapshot and epoch, the guest flag, the parent's own decisions without the second they were read, each visible source's digest and error, and the static children by entity. The rollup's clock moves by the minute, rounded up, so `rebellionSummary` can be up to 59 s ahead. Static children are borrowed on the ETag path and copied only for a body |
| F2 | `federation_threats::an_approval_grant_starts_one_run_not_one_per_presentation` | `a replayed grant ran the action again` (`ran.log` had two lines); then `a respelled grant ran the action again` for upper-case hex and a leading `+` | `spend` records each accepted grant under `<state>/runs/grants/` with `create_new`, before the run starts. Records are keyed by a digest of the decoded, signed statement (`grant::digest`), so neither a re-spelling nor another signature over it is a new grant, and a grant decodes only from lower-case hex. A second presentation is refused, and lapsed records are pruned |
| F3 | `federation_threats::a_source_cannot_send_the_servers_own_credentials_to_a_child` | The captured request carried `authorization: Bearer alice=tbx_…` | `source.token` and `source.env` refuse the server's own secrets: `SEIKIKA_*`, `OPENFGA_*`, libpq's `PG…` and `DATABASE_URL` (`sources::servers_own`). A `token` also may not be a credential the server holds for another service: `VAULT_*`, `AWS_*`, `AZURE_*`, `GOOGLE_*`, `CLOUDSDK_*`, `GITHUB_TOKEN`, `GH_TOKEN`, `GITLAB_TOKEN`. A command may still be given a cloud profile to read a bucket. The fetch refuses a token again at run time |
| T19 | `federation_threats::a_grant_for_one_child_is_refused_by_its_sibling` | `gamma's grant ran delta's action` (`delta/ran.log` existed) | The grant carries `child`, the child's `portal.name` from the preview the parent requested before approval, and `seikika run --grant` refuses a grant that names another portal before spending it (D01M99680QC7N3B29V16ZYKJJY8). The field is optional both ways: a grant that names no child is checked as before |
| Identity token | `http::tests::an_identity_token_goes_only_to_its_forges_own_api_over_https` | `github named no user for the token`: the token went to the server the checkout named as the forge's API | `seikika run --identity-token-file` sends the token only over HTTPS (or to loopback) and only to the forge's own host or its `api.` subdomain; anything else is refused before a request is made |
| F4 | `report::publications::tests::a_failing_child_cannot_write_the_parents_error_message`, `a_token_expiry_that_is_not_an_instant_is_dropped`, `a_git_remote_cannot_write_the_parents_error_message` | `the child wrote 1048668 bytes of the parent's error`; `remote: re-authenticate at https://renew.example …` | `problem_code` keeps a code of 1 to 64 lowercase letters, digits and hyphens. `seikika-token-expires` is kept only if it parses as an instant. `failure_line` skips `remote:` and `fatal: remote error` lines, drops control characters and keeps at most 200 characters |

**The F1 load probe.** The probe served a parent with one path source and four connections
sending `If-None-Match`, for 8 s, on a release build.

| Child publication | Before | After |
|---|---|---|
| 778 B | 28,237 req/s, p50 0.13 ms | 34,137 req/s, p50 0.10 ms |
| 14.3 MB, 240,000 decision rows | **9.5 req/s, p50 411 ms, p95 604 ms** | 36,216 req/s, p50 0.09 ms, p95 0.22 ms |

**How F2's fix fails.** It fails closed: a grant counts as used once it is accepted, even if the
run then fails, and the parent approves again. Two presentations at the same moment can't both
pass, because the record is created atomically.

**How the patches were reviewed.** An independent review of the first patches found the
respelled-grant bypass of F2 and the git-remote path around F4, and each got a red test before
its fix. It also found three gaps in F1's cache key and F3's list. The cache key changed on
every second for a portal with its own decisions, named static children by key rather than
entity, and left out the store epoch. F3's list missed credentials the server holds for other
services.

**Who F3's refusal affects.** It touches no example or test fixture in the repository. A portal
that named one of those variables now fails validation with a message naming the variable to
use instead.

## 7. Residual risks and next steps

| Residual | Why it remains | Next step |
|---|---|---|
| A child on an ephemeral CI runner (`ci`, `github-workflow`) keeps no record of a grant it has used | Each workflow run starts with an empty state directory | Record the grant where the child's forge can enforce single use: for example, create `refs/seikika/grants/<digest>` on the child's remote without force, which fails if it exists. Until then, an action with approvers should be idempotent, or run through a `local` runner or a served child |
| A grant names its child by `portal.name` only (T19) | Each child chooses its name, so two children with the same name that pin one parent's key and offer one action version on the same entity, inputs and effects still accept each other's grant within its 600 s. A child accepts a grant that names no child, so a parent that predates the field keeps working | Keep child portal names unique within a federation. The name binding stays (D01M99EFBG434RA3HMJ1AD7FASG); a binding to the child's repository identity or a key of its own is not pursued now |
| Approvers are named by forge login (`user:<login>`) where a forge lists no `users` | A forge can give a login to someone else after a rename or deletion; portal identities use numeric ids for this reason | List each approver's account id under the identity forge's `users` (D01M99EFBG434RA3HMJ1AD7FASG); `seikika validate` warns until they are. A served portal's sign-in (proxy or OIDC) is the identity provider's, not the forge's, and is not held to `users` |
| A child's version jump (T6) | The parent can't tell a jump from growth | Recovery runbook: the child starts a new epoch, or the operator deletes `<state>/served/<portal>/publications/<sha256 of the key>` and restarts the parent |
| A portal with more than 64 audiences read within one minute | Each distinct set of visible sources has its own rollup | Cache each child's contribution and combine per audience, if a portal reaches it |
| Manifest authors are trusted (T11) | A manifest already runs commands and connectors | Review manifest changes as privileged configuration; F3 removes the least visible way a change could leak the server's credentials |
| The state directory is trusted (T23, T24) | Files under it are as trusted as the binary | Keep it owned by the server's user |

## Sources

- OWASP Threat Modeling Project and the Threat Modeling Cheat Sheet (Shostack's four questions,
  STRIDE): https://owasp.org/www-project-threat-modeling/,
  https://cheatsheetseries.owasp.org/cheatsheets/Threat_Modeling_Cheat_Sheet.html.
- OWASP API Security Top 10 2023:
  - API4:2023 *Unrestricted Resource Consumption*:
    https://owasp.org/API-Security/editions/2023/en/0xa4-unrestricted-resource-consumption/
  - API10:2023 *Unsafe Consumption of APIs*:
    https://owasp.org/API-Security/editions/2023/en/0xaa-unsafe-consumption-of-apis/

  These were read through OWASP's localized pages and secondary summaries; the English pages
  were not fetched.
- MITRE CWE-294, *Authentication Bypass by Capture-replay*: a freshness mechanism such as a nonce
  or timestamp, together with a signature, so each message is accepted once.
  https://cwe.mitre.org/data/definitions/294.html.
- RFC 7519 §4.1.7 (`jti`): a token identifier "can be used to prevent the JWT from being replayed",
  with enforcement left to the verifier. https://www.rfc-editor.org/rfc/rfc7519.
- Backstage threat model (integrators are fully trusted; plugins are vetted like any package):
  https://backstage.io/docs/overview/threat-model.
- RFC 9110 §8.8.3 (ETag) and RFC 9111 §5.2.2 (`private`, `no-store`).
- Code: `crates/seikika-api/src/report/` (`etag.rs`, `publications.rs`, `publications/fetch.rs`),
  `crates/seikika-model/src/sources.rs`, `crates/seikika-cli/src/run.rs`,
  `crates/seikika-exec/src/grant.rs`, `npm/report-ui/src/lib/federation.ts`.
- Tests: `crates/seikika-cli/tests/federation_threats.rs`, and the tests named in §6.
