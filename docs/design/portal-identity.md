# Portal Identity: A Portal Is the Repository That Defines It

*Status: built ([D01M98P6QRFA027AG7C9RZTGEXR](../decisions/D01M98P6QRFA027AG7C9RZTGEXR.md),
[D01M98P6QSRGD4PP6727QGPHFPX](../decisions/D01M98P6QSRGD4PP6727QGPHFPX.md),
[D01M9967ZPJWQQEPY3VJF7V0X95](../decisions/D01M9967ZPJWQQEPY3VJF7V0X95.md)) in
`crates/seikika-identity`, with `portal.identity`, `reportSources.<key>.publisher` and
`federation.identityProviders` in the manifest. This document is about the box: how a parent
knows which portal published what it reads. It adds no tool.*

## 1. Conclusion

| Question | Answer |
|---|---|
| What is a portal's identity? | `provider:authority/subject`. For a portal built by a forge's CI, the repository's numeric id on the forge's host, such as `github:github.com/812345601`. Names are labels: a forge reuses a name after a rename or deletion, never an id |
| Who establishes it? | A provider, where the report is built. `github` and `gitlab` are built in, one adapter per forge. `declared` names a portal no forge builds. A command provider brings any other scheme |
| What does a report carry? | `publication.publisher`: the identity, how it was established (`via`), and attributes such as `repository`, `ref`, `workflow` and `run`. No token |
| What does a parent pin? | Per source: the identity, and optionally how it was established (`via: [github-oidc]`), attributes (`ref: refs/heads/main`), whether evidence is required, and which provider verifies it (`verifier`) |
| What does it stop? | One portal being read as another, by a copied workflow or a wrong name. A branch or a fork publishing where only `main` may. A report built outside CI under a borrowed name, when the forge's token is in reach |
| What does it not stop? | Anyone who can write a publication forging its claim. That is safety, not security, unless a provider verifies evidence (§5) |

## 2. The problem

[Federated storage](./federated-storage.md) §10 records that command and git sources trust their
bytes: "a command can print anything". A `digest` pins staged bytes, not who staged them. The DX
example made the gap concrete: every team's workflow held one database credential that could write
every team's rows, and nothing but convention kept one team's workflow from replacing another's
publication. A copied workflow with the wrong portal name would have done it by accident.

## 3. The model

```text
 where the report is built                       where it is read
 ┌──────────────────────────────┐               ┌──────────────────────────────────┐
 │ portal.identity: github      │               │ reportSources.payments:          │
 │   provider.claim(env)        │  report.json  │   publisher:                     │
 │   → publication.publisher ───┼──────────────▶│     id: github:github.com/8123…  │
 │     {id, via, attributes}    │  any transport│     attributes: {ref: …/main}    │
 └──────────────────────────────┘               │   check(pin, publisher, bytes)   │
                                                └──────────────────────────────────┘
```

`seikika_identity::Provider` has two methods. `claim` runs where the report is built and returns
the identity, or nothing when the provider's environment is absent, such as a local run.
`verify` runs where it is read and checks evidence over the publication's bytes. Built-in
providers have none to check.

| Provider | Identity | Claim | Evidence |
|---|---|---|---|
| `github` | `github:<host>/<repository id>` | With `id-token: write`: an Actions OIDC token for audience `seikika`, verified against the issuer's keys, then dropped (`via: github-oidc`). Without: the runner's variables (`github-environment`) | None |
| `gitlab` | `gitlab:<host>/<project id>`, the project whose pipeline ran (`job_project_id`) | An `id_tokens` token the job declares (`SEIKIKA_ID_TOKEN`), verified the same way (`gitlab-oidc`). Without: the job's variables (`gitlab-environment`) | None |
| `declared` | `declared:<authority>/<subject>`, as the manifest says | The manifest's own word | None |
| a command (`federation.identityProviders`) | `<name>:<authority>/<subject>`, its own scheme only | `<command> claim` prints it | `<command> verify` reads the bytes on standard input |

The claim's attributes come from the token's verified claims when there is one:

| Attribute | GitHub claim | GitLab claim | Use |
|---|---|---|---|
| `repository` | `repository` | `job_project_path` | A label for people. Never the key |
| `ref` | `ref` | `ref_path` (`refs/heads/…`, `refs/tags/…`) | Pin `refs/heads/main` |
| `protected` | — | `ref_protected` (`"true"`, `"false"`) | Pin `"true"`: any protected branch or tag |
| `workflow` | path of `workflow_ref` | path of `ci_config_ref_uri` | Pin the reviewed workflow file |
| `event` | `event_name` | `pipeline_source` | Audit |
| `run`, `runNumber`, `attempt` | `run_id`, `run_number`, `run_attempt` | `pipeline_id` | Ordering in a store (the DX example) |
| `source` | — | `source_project_id`, when it is not the job's project | Names a fork whose merge request ran here (§3.1) |

GitLab's token also carries the user's login and email (`user_login`, `user_email`). They are not
copied into the claim.

A parent's check (`seikika_identity::check`) refuses a publication with no publisher, another
identity, or another value for a pinned attribute. It refuses one whose provider rejects its
evidence, or that has none when the source requires it. The source keeps the last publication it
accepted and shows the refusal, as it does for a digest mismatch. A remembered publication is
checked again when a served parent restarts. An accepted source shows `publisher: {id, via,
verified}` in the report.

### 3.1 Merge requests from forks

A maintainer can run a fork's merge request in the project's own pipeline, with the project's
runners and secrets. GitLab then issues a token whose `job_project_id` is the project and whose
`project_id` and `source_project_id` are the fork. The commit, the pipeline definition and the ref
are the fork's: GitLab CE 19.6.2 gave `ref_path: refs/heads/main` for a fork's `main`, and a
`ci_config_ref_uri` that names the project's path with the fork's ref.

The claim is therefore the project's identity, since its pipeline and credentials published it,
with `source: gitlab:<host>/<fork id>` and without `ref`, `workflow` or `protected`. A pin on any of
those refuses it, because a publisher that states no value for a pinned attribute is refused.
Without `job_project_id` (GitLab before 18.4) a token naming another project than the job's cannot
say whose pipeline ran, and the claim fails. On GitHub a fork's pull request carries
`refs/pull/<n>/merge`, which a pin on `refs/heads/main` refuses; `pull_request_target` runs the
base's workflow on the base's ref, so a parent that must exclude it pins `event: push`.

## 4. Configuration

```yaml
# The team's portal
portal:
  name: payments
  identity: {provider: github}        # gitlab: {provider: gitlab, token: SEIKIKA_ID_TOKEN}
                                      # elsewhere: {provider: declared, id: declared:portals.acme.example/payments}

# The organization's portal
federation:
  reportSources:
    payments:
      title: Payments
      url: https://acme.github.io/payments/
      publisher:
        id: github:github.com/812345601
        via: [github-oidc]                # optional: refuse a claim read from CI variables
        attributes: {ref: refs/heads/main, workflow: .github/workflows/seikika.yml}
        verifier: attest                  # optional: a provider below checks the evidence
        evidence: required
  identityProviders:
    attest: {command: [./attest-verify]}  # say, a wrapper of gh attestation verify
```

`gh api repos/OWNER/NAME --jq .id` prints a repository's id, and `seikika identity` prints the
claim a report built here would carry. `via` lists the ways a claim may have been established:
`github-oidc` and `gitlab-oidc` when the forge's token was verified, `github-environment` and
`gitlab-environment` when the claim was read from CI variables, `declared`, or a command
provider's own. A claim made another way is refused like an attribute that differs. Without
`verifier`, the verifier is the command provider named like the identity's scheme, if there is
one. Validation refuses an unknown provider, an option the provider does not take, a `verifier`
that is not declared, and `evidence: required` with no provider here that can verify it. It warns
(`identity.evidence-optional`) when a pin has a verifier but evidence stays optional
([D01M9967ZPJWQQEPY3VJF7V0X95](../decisions/D01M9967ZPJWQQEPY3VJF7V0X95.md)). A parent reads
only the attributes that are strings and skips the rest, so a newer publisher can add others.

## 5. Evidence and signing

No token is stored, in a report or anywhere else
([D01M98P6QSRGD4PP6727QGPHFPX](../decisions/D01M98P6QSRGD4PP6727QGPHFPX.md)). An earlier version
of the DX example stored GitHub's token beside each publication with its audience bound to the
report's digest. That token is a bearer credential while it lives, and a token's header and
signature without its payload cannot be verified, because the forge serializes the payload.

Signing is therefore optional and pluggable. A command provider's `verify` gets the publication's
bytes and the claim, and answers verified, no evidence, or refused. The intended first providers
wrap existing tools:

| Evidence | Tool | Stored | Limits |
|---|---|---|---|
| GitHub artifact attestation of `report.json` | `gh attestation verify --repo … --signer-workflow …` | Nothing beside the report: GitHub keeps the attestation by digest | Private repositories need GitHub Enterprise Cloud; verification calls GitHub's API |
| Sigstore keyless signature | `cosign verify-blob --bundle … --certificate-identity … --certificate-oidc-issuer …` | A bundle (certificate, signature, log entry). Not a credential | The public log publishes the repository's name |

A source that needs security rather than safety sets `publisher.evidence: required`, declares
such a provider, and names it as the pin's `verifier` when the identity's scheme is built in (a
`github:` identity backed by a GitHub attestation, say).

## 6. In the DX example

[examples/dx-federation](../../examples/dx-federation/README.md) keys each publication by
`publication.publisher.id`, so one team's workflow cannot overwrite another's rows by mistake, even with the
same portal name. Its `read` refuses a row whose stored publisher differs from the claim inside
its bytes. The organization's portal pins each source as in §4. The store's schema is a
[schema contract](./schema-contracts.md). Through the [DX proxy](./dx-proxy.md), the claim comes
from a token the proxy verified rather than from the report, which turns §7's safety into
security against the teams.

## 7. Limits

- **Safety, not security.** A claim without evidence is as good as whoever can write the
  publication. Where the DX credential is shared, the checks protect honest teams from each other's
  mistakes, not from someone who skips the fitting; the [DX proxy](./dx-proxy.md) removes that.
  Pinned attributes are the publisher's word too, and so is `via`: pinning `via: [github-oidc]`
  refuses an honest build that fell back to CI variables, not a forger who writes `github-oidc`.
- **Optional evidence stops no attacker.** With `evidence: optional` a publication without
  evidence is accepted, so removing it passes. `seikika validate` warns
  (`identity.evidence-optional`) wherever a pin has a verifier and evidence is optional; use
  `required` there.
- **A verifier runs a program on a child's bytes.** It gets `PATH`, `HOME` and the variables it
  lists, never the server's own (`identity.env`, like a command source). A served parent runs it
  before taking the sources' lock, on a refresh and when it restores remembered publications at
  startup.
- **Forge outage.** A claim that can reach a token needs the forge's token endpoint and keys. It
  fails rather than falls back, so a report is never quietly published without its identity.
- **GitLab.com.** The adapter was run against GitLab CE 19.6.2 (research log 2026-12-07), over
  HTTPS with a private CA and over loopback HTTP, and step 10 of `scripts/gitlab-acceptance.sh`
  keeps it so. GitLab.com's issuer was read (`https://gitlab.com`, keys on the same host), not
  run against.
- **GitLab's documentation and its behaviour differ.** It documents `ci_config_ref_uri` as `null`
  when the pipeline definition is in another project; 19.6.2 sends
  `<host>/<project>//<file>@<other project>@<ref>`, read as `workflow: <file>@<other project>`.
- **Undocumented GitHub claims.** `sha` and `ref_protected` appear in GitHub's examples but not
  its claims reference. `sha` is carried as an attribute for people; nothing is decided on it.
- **Served portals.** A portal served by `seikika serve` stamps no publisher yet; only reports
  written by `seikika report` do.

## Sources

- GitHub Docs, OpenID Connect reference: claims, `aud`, issuers, `id-token: write`
  (`content/actions/reference/security/oidc.md` in github/docs, read 2026-12-07).
- GitHub Docs, `run_id`: "A unique number for each workflow run within a repository"
  (`data/reusables/actions/run_id_description.md`).
- GitHub Docs, artifact attestations plans and offline verification
  (`data/reusables/gated-features/attestations.md`; `verify-attestations-offline.md`).
- actions/toolkit `packages/core/src/oidc-utils.ts`: the token request (`&audience=`, bearer
  `ACTIONS_ID_TOKEN_REQUEST_TOKEN`, response `value`).
- github/actions-oidc-debugger README: a real token with `exp - iat` = 21600 s (secondary).
- GitLab Docs, `doc/ci/secrets/id_token_authentication.md` (token payload) and
  `doc/ci/variables/predefined_variables.md` in gitlab-org/gitlab, read 2026-12-07; claims checked
  against tokens from GitLab CE 19.6.2
  ([research log](../research-log/2026-12-07-portal-identity-on-a-real-gitlab.md)).
- RFC 8725, JSON Web Token Best Current Practices, §2.8, §3.1, §3.9; RFC 7515 Appendix F
  (detached content); RFC 8017 §8.2.2 (read from GitHub mirrors).
- [federated-storage.md](./federated-storage.md) §5 (transports) and §10 (command sources trust
  their bytes).
