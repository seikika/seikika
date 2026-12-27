---
id: D01M8XKPHC4GD3K6545AZ74WSGT
decided: 2026-12-03T20:00:00Z
---

# A parent treats what a child publishes as untrusted input

## Decision Outcome

The federation threat model rates four findings as top risks, and each was exploited before it
was patched. These rules close them.

1. **A child's publication may not set the cost of the parent's reads.** The decision rollup
   that every read needs for its ETag is computed once per distinct input and reused, up to 64
   at once. The key is the snapshot and epoch, the guest flag, the parent's own decisions
   (without the second they were read), each visible source's digest and error, and the static
   children by entity. The rollup's clock moves by the minute, rounded up. A read that ends in
   304 borrows a static child's report instead of copying it. One 14 MB child had taken the
   parent's conditional reads from 28,237 to 9.5 per second; they are 36,216 now.
2. **One approval starts one run.** A child records each approval grant it accepts, by a
   digest of the decoded statement the parent signed, atomically, before the run starts. A grant
   decodes only from lower-case hex, so it has one spelling. A grant presented again is
   refused, even if the first run failed. Ephemeral CI runners keep no record yet; see the
   threat model §7.
3. **A source sends its own token, never the server's.** A source's `token`, or a command
   source's `env`, may not name the server's own secrets: `SEIKIKA_*`, `OPENFGA_*`, libpq's
   `PG…` or `DATABASE_URL`. A `token` also may not name a credential the server holds for
   another service: `VAULT_*`, `AWS_*`, `AZURE_*`, `GOOGLE_*`, `CLOUDSDK_*`, `GITHUB_TOKEN`,
   `GH_TOKEN` or `GITLAB_TOKEN`. `seikika validate` refuses it as `source.token` or
   `source.env`, and the fetch refuses a token again.
4. **The parent's own words about a source are the parent's.** From a failing child the parent
   keeps a problem code only if it is a code: 1 to 64 lowercase letters, digits and hyphens.
   It keeps `seikika-token-expires` only if it is an RFC 3339 instant. From a failed git or
   command read it keeps the process's own first line, never a `remote:` line, cut to 200
   characters.

Accepted, with reasons in the threat model:
- A child's claim about how fresh its data is.
- A child's version jump within one epoch.
- Manifest authors and the state directory are trusted, as Backstage trusts its integrators.

## More Information

See [the federation threat model](../design/federation-threat-model.md). This extends
[federated storage](./D01M8WVY9E7G9NKSNS232FAKY7T.md), [its load fixes](./D01M8X0H9P09W6332VHGZZ5RQXN.md)
and [federated actions](./D01M86BY3YQX3SA1W99QXF1QA1H.md).
