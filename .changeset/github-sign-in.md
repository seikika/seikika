---
"seikika": minor
---

People can sign in to a shared portal with their GitHub.com accounts. Set `SEIKIKA_AUTH_MODE=github` with `SEIKIKA_GITHUB_CLIENT_ID`, `SEIKIKA_GITHUB_CLIENT_SECRET` and `SEIKIKA_PUBLIC_URL`. A person is the catalog `User` whose `externalIds` contain `github-id:` and their numeric account ID, or `github-node-id:` and their GraphQL node ID.

The Backstage package's `githubIds` parameter reads those IDs from the `github.com/user-id` annotations of the connector entry you name. A map rule can now read `connector`, the name of the entry that delivered the record.
