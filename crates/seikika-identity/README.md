# seikika-identity

[Identify the publisher of a child portal](https://seikika.com/concepts/federation/).

Tells a parent portal which repository, or other principal, published a child portal's report.
This crate is about the box: it carries a publisher's identity with its publication and checks it
against what the parent pins. It adds no tool.

A portal's identity is `provider:authority/subject`, such as `github:github.com/812345601` for a
GitHub repository by its numeric id. A provider establishes it where the report is built:

| Provider | Identity | How the claim is made |
|---|---|---|
| `github` | the repository id on a GitHub host | An Actions OIDC token, verified against the issuer's keys and then dropped, or the runner's environment |
| `gitlab` | the project id on a GitLab instance | A CI `id_tokens` token, verified the same way, or the job's environment |
| `declared` | any id the operator assigns | The manifest says so. For portals that no forge builds |
| a command | whatever the command claims under its own name | An external program, which may also verify evidence such as a signature |

Tokens are verified with the `jsonwebtoken` crate on its aws-lc-rs backend, the one the rest of the
workspace uses: RS256 only, keys from the issuer's JWKS found by OpenID discovery on the issuer's
own host. No token is stored. A claim without evidence gives safety, not security: it stops one
team's portal from being read as another's by mistake, and anyone who can write the publication can
still forge it. A command provider can add evidence that a parent verifies.

This Rust crate is part of the Seikika framework. Use it when maintaining Seikika's internals.

## Where to start

- [Portal identity design](https://github.com/seikika/seikika/blob/main/docs/design/portal-identity.md)
- [Rust API source](https://github.com/seikika/seikika/blob/main/crates/seikika-identity/src/lib.rs)
