---
date: 2026-12-26
---

# Prove integrations without real accounts

**Question.** GitHub sign-in, service templates, email, Slack and managed Kubernetes sign-in had only met
stand-ins written beside the code. What can be shown without an account at any of the services?

**Answer.** Most of the protocol, and it found six faults. The table of what is shown and what still
needs the real service is [integration evidence](../design/integration-evidence.md).

| Run | Result |
|---|---|
| `npm --prefix scripts/github-emulate test` | 11 of 11, 2 of them new. Requests are checked against `@octokit/openapi` 24.0.0 |
| `experiments/real-integrations/github-sign-in/run.sh` | 6 of 6, with Emulate 0.15.0 and Chromium |
| `experiments/real-integrations/messages/run.py` | PASS, with docker-mailserver 15.1.0 (Postfix 3.7.11, Dovecot 2.3.19.1) and Mattermost 11.2 |
| `experiments/real-integrations/cloud-clusters/run.py` | PASS in 34 seconds, with k3s v1.34.1, aws-iam-authenticator 0.7.25, Keycloak 26.4, moto and google-auth 2.63.7 |

**The 404 fault in a portal.** On main at 7d1883b2, `seikika serve` read the reference portal from its GitHub
mock, which then answered 404 for the organization. With five repositories the portal kept every record,
logged `held resync deletes`, and moved `last_read` forward. With one repository, the `github` connector's
read deleted it, and the `git-files` connector's read deleted its catalog file, so it lost its owner and
tier. With the fix, both kept the record and the old `last_read`.

**Answers from real services.** All were public and needed no account.

- GitHub.com, reading this repository: `GET /commits/v9-nope` answers 422 with `No commit found for SHA`.
  Missing refs, trees, branches, blobs and files answer 404.
- `login.microsoftonline.com` parsed the connector's form. It answered HTTP 400 with `AADSTS50059` for the
  tenant name `organizations`, and the connector showed that reason. A malformed assertion answers
  `AADSTS5002710`, with the trace ids on the same line. `azure-identity` sent the same five fields to the
  same address and got the same answer.

**Differences from the real services that the runs work around.** Emulate has no PKCE. Keycloak refuses a
`client_id` that is not the assertion's subject, where Entra needs the application's id, so the stand-in
checks that field and leaves it out. The API server ran without nodes, so no pod started and the pods'
tokens came from the TokenRequest API.

**Read, not run.** Slack's pages on webhooks and formatting, GitHub's on OAuth apps and permissions, and
Google's on SMTP relays were read through a web reader that summarizes, on this date. The source of
gke-gcloud-auth-plugin and kubelogin was read directly. Microsoft's post on the end of password sign-in
for SMTP did not load. The dates are from a copy of its message to administrators of 2026-12-23,
[MC1603745](https://mc.merill.net/message/MC1603745), a secondary source: off by default from late January
2027, for every tenant by mid-March, with temporary exemptions.

**Third-party review** (D01M9DTZ6P8F44KYTRDCZH15QMB). Added to the repository: `ajv` 8.20.0 (MIT) for tests,
and an excerpt of GitHub's API description (MIT, notice kept in the file). Used only to run the
experiments, unmodified and not distributed: docker-mailserver (MIT), Mattermost Team Edition (its
compiled release is MIT), Keycloak, k3s, moto, aws-iam-authenticator, botocore and google-auth
(Apache-2.0), azure-identity, PyJWT and Emulate as already used (MIT, MIT, Apache-2.0). Reviewed by the Claude
session that made the change, for the maintainer to confirm in the pull request.
