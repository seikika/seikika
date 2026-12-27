# Integration evidence

*Status: current on 2026-12-27. About the box: what its connections to hosted services were tested
against.*

Nobody working on these integrations had an account at GitHub.com for the purpose, at Slack, at a mail
provider or at a cloud. They were tested against other people's software and published contracts
instead. **No integration below has run against the real service**, except for the few public answers
that the table names. Guides and comparisons must claim no more than this table.

| Integration | Shown | How | Needs the real service |
|---|---|---|---|
| Service templates and the GitHub connector | Each request is one GitHub documents, with known parameters and body fields. GitHub's published example answers become records. A repository is created, filled and read back | The connector's tests against Emulate, through a check against GitHub's API description ([scripts/github-emulate](../../scripts/github-emulate/README.md)). GitHub.com answered reads of this repository, such as 422 for a missing tag | Creating a repository with the documented permissions, an app that is installed on selected repositories, rate limits, and `GET /repositories/{id}`, which GitHub's description leaves out |
| Backstage templates that publish to GitLab | Projects, files, merge requests, groups, variables, issues and pipelines are made as the preview said, with a group access token | GitLab CE 19.6.1 in [templates.test.mjs](../../scripts/gitlab/templates.test.mjs) | GitLab.com, its rate limits, and features of paid editions |
| Backstage templates that change Gitea, Argo CD and Kubernetes | Repositories, applications, projects and objects are made as the preview said, and refused ones stop it | Gitea 1.25, Argo CD 2.6 and a Kubernetes 1.34 API server without a node, in [template-places](../../scripts/template-places/harness.sh) | A managed cluster, a synced application, and an Argo CD behind single sign-on |
| GitHub sign-in | The unchanged portal calls `https://github.com` and `https://api.github.com`, sends PKCE and every documented field, signs in the account with the catalog's id and refuses another | Chromium and Emulate behind a proxy that stands for both names ([github-sign-in](../../experiments/real-integrations/github-sign-in/run.sh)). Emulate has no PKCE, so the proxy checks it | An app registered on GitHub.com, and its consent page |
| Entra ID and Okta provisioning | Every way that either documents to deactivate, delete, rename, add and remove takes effect, also when processes die and answers get lost. A sign-in finds the person by a permanent ID | Requests written from both vendors' documentation, the independent client `scim2-tester`, and [random changes under failures](../../scripts/scim-acceptance.py) compared with what each person can open. A local OpenID Connect provider for the sign-in | What a tenant sends with its default mappings, its schedule and retries, and the values of `externalId`, `oid` and `sub` |
| Email | STARTTLS and TLS, login, UTF-8 subjects, delivery, a wrong password, and a sender the account may not use | Postfix and Dovecot in [messages](../../experiments/real-integrations/messages/run.py) | A hosted provider: its limits, spam filtering, and SPF and DKIM for the sender's domain |
| Slack format | The title cannot mention a channel or disguise a link, and the portal's link works | Mattermost, which reads Slack's format, in the same run. It shows both when they are not escaped. Method, content type, `text`, escapes and error statuses agree with Slack's documentation and `@slack/webhook` | A Slack workspace: how it looks there, and rate limits |
| EKS sign-in | The cluster accepts the token as the mapped role. A token for another cluster name, and another service account, are refused | A k3s API server that asks AWS's `aws-iam-authenticator`. A local STS checks the pod's token against the cluster's keys, and the signature with botocore ([cloud-clusters](../../experiments/real-integrations/cloud-clusters/run.py)) | IAM trust policies, access entries, and Pod Identity's agent |
| AKS sign-in | The cluster accepts the token and its group. Another service account is refused | The same API server through OpenID Connect, with Keycloak in Entra's place. The form equals the one `azure-identity` sends. Entra itself refused an unregistered tenant with a reason that the connector passed on | Entra's federated credential, its token's claims, and an AKS cluster |
| GKE sign-in | The request equals the one `google-auth` sends for the scopes of `gke-gcloud-auth-plugin` | The same run, which compares both requests | Everything after the request: no part of this run can judge a Google token |
| Tool panels for Sentry and Azure DevOps | The unchanged Sentry package shows errors that Sentry's own SDK sent. Azure DevOps answers all three requests about a public project | [tool-panels](../../experiments/tool-panels/run.sh): GlitchTip, which copies Sentry's API, and `dev.azure.com`. Each vendor's API description has every request and field | Sentry itself, and a private Azure DevOps organization with an open pull request |
| Tool panels for Jira, PagerDuty, Datadog and GitHub's security alerts | Each request and field is one that the vendor describes. For Jira, a widely used client sends the same search and accepts the stand-in's answer | The same script, with the vendors' API descriptions and `jira.js` | Any answer from an account |
| Catalog files and documents from GitLab | On a real server, entities and documents equal those of local checkouts. Pushes, removals, renames, archives, tokens with too little access or revoked, GitLab's own request limit, a private certificate and a path prefix behave as the guide says. A public project on GitLab.com equals its clone | GitLab CE 19.6.1 with the [connector](../../experiments/real-integrations/code-hosts/gitlab.py), and with a [portal](../../experiments/real-integrations/code-hosts/portal.py) that moves from checkouts to GitLab | A token on GitLab.com, its limits, and an older GitLab |
| Catalog files and documents from Azure DevOps Services and Bitbucket Cloud | Every file of a small public repository on each service equals its clone, read without a token, at one commit and then at the next | [public.sh](../../experiments/real-integrations/code-hosts/public.sh) against `dev.azure.com` and `api.bitbucket.org`. Private repositories, tokens, Entra sign-in and limits ran only against stand-ins written from the vendors' documentation | Any answer to a token |
| Catalog files from Azure DevOps Server and Bitbucket Data Center | Requests and answers as documented | Stand-ins only, in the same tests. Bitbucket Data Center was not run: Atlassian publishes its time-limited licenses for testing Marketplace apps, and this use was unclear | Everything |

## What the tests found

| Fault | Effect on the real service | Now |
|---|---|---|
| A missing template tag was expected to answer 404 | GitHub.com answers 422, so the preview failed with an HTTP error | The preview says that the tag was not found |
| A 404 for the organization's repositories was read as an empty list, in the `github` and `git-files` connectors | After a credential lost access, the read counted as fresh, and a catalog with a single repository lost it. A catalog with more kept them, because the portal holds a read that would remove 90% or more of a kind | The read fails, and its time stays that of the last good one |
| The GKE request named no scopes | The token could name its account by number, so a role bound to its email would not match | The connector asks for the scopes Google's plugin asks for |
| The portal greeted mail servers as `[127.0.0.1]` | Google recommends that a client greets its mail relay with a domain name | It greets with the domain of `from` |
| A failed GitHub or OIDC request was logged without its cause | An operator could not tell a certificate from a name that does not resolve | The log ends with the cause |
| Entra puts its trace ids on the same line as the reason | The error ended in ids | The reason alone is shown |

## Keep it current

Run [the experiments](../../experiments/real-integrations/README.md) after a change to one of these
integrations. The GitHub contract check runs in CI, and the others do not. When someone tries a real
service, record it in the [research log](../research-log/README.md) and change the row here and the
limits in the guide.

## Sources

Pages were read through a web reader that summarizes. The [research log](../research-log/2026-12-26-prove-integrations-without-real-accounts.md)
says which.

- Microsoft: [SCIM endpoint](https://learn.microsoft.com/en-us/entra/identity/app-provisioning/use-scim-to-provision-users-and-groups),
  [compatibility flag](https://learn.microsoft.com/en-us/entra/identity/app-provisioning/application-provisioning-config-problem-scim-compatibility),
  [claims reference](https://learn.microsoft.com/en-us/entra/identity-platform/optional-claims-reference)
- Okta: [SCIM 2.0 protocol reference](https://developer.okta.com/docs/api/openapi/okta-scim/guides/scim-20/)

- GitHub: [REST description](https://github.com/github/rest-api-description) through
  [`@octokit/openapi`](https://www.npmjs.com/package/@octokit/openapi),
  [authorizing OAuth apps](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps),
  [permissions for GitHub Apps](https://docs.github.com/en/rest/reference/permissions-required-for-github-apps)
- Slack: [incoming webhooks](https://docs.slack.dev/messaging/sending-messages-using-incoming-webhooks/),
  [formatting text](https://docs.slack.dev/messaging/formatting-message-text/)
- Google: [SMTP relay](https://support.google.com/a/answer/2956491),
  [gke-gcloud-auth-plugin](https://github.com/kubernetes/cloud-provider-gcp/tree/master/cmd/gke-gcloud-auth-plugin)
- AWS: [aws-iam-authenticator](https://github.com/kubernetes-sigs/aws-iam-authenticator)
- Microsoft: [kubelogin](https://github.com/Azure/kubelogin)
