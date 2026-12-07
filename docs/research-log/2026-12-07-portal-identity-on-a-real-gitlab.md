---
date: 2026-12-07
---

# Portal identity on a real GitLab


**Context:** [portal-identity.md](../design/portal-identity.md) §3.1 and §7, D01M98P6QRFA027AG7C9RZTGEXR

**Conclusion.** The `gitlab` identity provider works against real GitLab CE 19.6.2 ID tokens, and
the run found one security defect that a test double had not. In a merge request from a fork that
a maintainer runs in the project's own pipeline, the token's `project_id` is the fork, the job is
the project's, and the ref is the fork's. The adapter refused that pipeline outright, and the
obvious fix, keying on the job's project with the token's ref, would have let a fork's `main` pass
a parent's pin on `refs/heads/main`. The claim now names the job's project, adds `source`, and
drops `ref`, `workflow` and `protected`, so such pins refuse it. Step 10 of
`scripts/gitlab-acceptance.sh` keeps this true in CI.

## Setup

- `gitlab/gitlab-ce:19.6.2-ce.0` in Docker on a 4-vCPU, 15 GB VM, first at
  `https://gitlab.test:8929` with a certificate from a private CA (the self-managed case), then
  through `scripts/gitlab/harness.sh` at `http://127.0.0.1:8929`. First boot: 180 s.
- GitLab Runner 19.6.2 with the shell executor, running the `seikika` binary built from this
  branch. Jobs declared `id_tokens: {SEIKIKA_ID_TOKEN: {aud: seikika}}`.
- A probe job printed each token's header and payload (never its signature) beside the output of
  `seikika identity` and `seikika report`; a parent portal then read the reports with a pin.

## What GitLab sent

| Observation | Value |
|---|---|
| Discovery | `issuer` is `external_url` with its port (`https://gitlab.test:8929`); `jwks_uri` on the same host; `id_token_signing_alg_values_supported: [RS256]` |
| Lifetime | `exp − iat` = 3600 s (the job's timeout); `nbf` = `iat − 5` |
| Types | Ids are strings (`"project_id": "1"`) except `runner_id`, a number; `ref_protected` is `"true"`/`"false"` |
| Personal data | `user_login`, `user_email`, `user_access_level` in every token |
| Branch pipeline | `project_id` = `job_project_id` = `source_project_id`; `ref_path: refs/heads/main` |
| Tag pipeline | `ref_path: refs/tags/v1.0.0`, `ref_protected: "false"` (tags are not protected by default) |
| Fork's merge request in the fork | Every id is the fork's |
| Fork's merge request run in the parent (`POST /projects/:id/merge_requests/:iid/pipelines`) | `job_project_id` and `CI_PROJECT_ID` are the parent; `project_id` and `source_project_id` are the fork; `ref_path` is the fork's branch; `ci_config_ref_uri` is `<parent path>//.gitlab-ci.yml@refs/heads/<fork branch>` |
| Pipeline definition in another project (`ci_config_path: .gitlab-ci.yml@acme/ci-templates`) | `ci_config_ref_uri` is `gitlab.test:8929/acme/platform//.gitlab-ci.yml@acme/ci-templates@refs/heads/main`. GitLab's documentation says `null` |

## Results

| Case | Before | After |
|---|---|---|
| Push to `main`, token for `seikika` | `gitlab:gitlab.test:8929/1`, `gitlab-oidc`, `ref: refs/heads/main` | The same, with `protected: "true"` |
| Token for another audience | `the token's audience is not seikika`, exit 2 | Unchanged |
| No `id_tokens` | Same id, `gitlab-environment` | Unchanged |
| Tag | `ref: refs/tags/v1.0.0` | Unchanged; a parent pinned to `refs/heads/main` refuses it |
| Fork's merge request, run in the parent | `CI_PROJECT_ID 1 contradicts the token's project_id 3`: the report failed | The parent's id with `source: gitlab:…/3`, no `ref`, `workflow` or `protected`; with and without a token |
| The same from the fork's own `main` | (would have been refused as above) | Same as above: a pin on `refs/heads/main` refuses it with "the publisher states no ref" |
| Fork's own pipeline | `gitlab:…/3` | Unchanged; a parent pinned to `…/1` refuses it |
| Pipeline definition in another project | `workflow: .gitlab-ci.yml@acme/ci-templates` | Unchanged; a pin on `.gitlab-ci.yml` refuses it |
| CA not trusted | `error sending request for url (…)` | `… client error (Connect): invalid peer certificate: UnknownIssuer` |
| A malformed token | `bad base64url length` | `the ID token in SEIKIKA_ID_TOKEN: bad base64url length` |

A parent portal with five `command` sources, each pinned to `gitlab:gitlab.test:8929/1` and
`refs/heads/main`, read the five real reports: `main` fresh; the tag, the fork's merge request run
in the parent, the fork's own pipeline and another project unavailable, each with the reason above.

`cargo test -p seikika-identity`: 13 passed, three of them built from the claims above (a branch
pipeline's claims keep nothing of the user; a fork's merge request run here names its source and
no ref, with a token and from the variables; a token without `job_project_id` for another project
is refused). `scripts/gitlab-acceptance.sh` steps 0–10 passed on the harness with 19.6.2.

## Found along the way

- `seikika report` dropped report sources that are not public from an offline report without a
  word; sources default to admins. It now prints a `NOTE` naming them.
- A self-managed GitLab with a private CA needs the job to trust it: `SSL_CERT_FILE` must hold
  that CA, and the instance's host must be in `NO_PROXY` where a proxy is set. Seikika's client
  uses the platform verifier, which honours both.
- A merge request just opened refuses `POST …/pipelines` for a few seconds; the acceptance retries.

## Not verified

- GitLab.com: its discovery document was read (`issuer: https://gitlab.com`, `jwks_uri` on the
  same host); no pipeline ran there.
- GitLab before 18.4, which sends no `job_project_id`: covered by a unit test built from 19.6.2's
  claims with the newer ones removed, not by a real instance.
