---
name: identity
description: >-
  Prints the publisher identity a portal's reports would carry if built here: the claim its portal.identity provider makes, such as github:github.com/<repository id>. Use when setting up portal.identity or a parent's publisher pin, or when a parent refuses a source's publisher.
---

# seikika identity

1. Run it on the portal directory in the environment where its report is built, such as a
   GitHub Actions job with `id-token: write`.
2. Read the JSON: `id` is what a parent pins in `reportSources.<key>.publisher.id`; `via` says
   whether a forge token was verified (`github-oidc`) or only the CI's variables were read
   (`github-environment`); `attributes` holds `ref`, `workflow` and the rest a parent may pin.
3. Exit 1 means the manifest declares no identity, or the provider found no environment of its
   own here, such as a local run: reports built here carry no publisher, and a pinned parent
   refuses them. Exit 2 means the claim failed, such as a token that does not verify.

```
seikika identity .seikika
gh api repos/OWNER/NAME --jq .id
```

No token is printed or stored. A claim without evidence is safety, not security; a source that
needs more sets `publisher.evidence: required` with a provider that verifies evidence
(docs/design/portal-identity.md).
