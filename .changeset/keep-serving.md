---
"seikika": minor
---

More faults are met before they reach people.

- When a remote connector's process ends, its successor reads the kinds without a `freshness` policy again, as a built-in connector's does.
- An approval waits for the action's connector (HTTP 503) also when the connector was away at the request, so nobody approves effects that no one has seen.
- A repository template refuses the names `.github`, `.github-private` and `ORGANIZATION.github.io`, which GitHub uses for the whole organization.
- The log says once when the identity provider does not state whether it verified an email.
- The git-files connector skips a `catalog-info.yaml` that links to a file outside its checkout.
