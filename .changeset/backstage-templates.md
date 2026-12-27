---
"seikika": minor
---

The GitHub connector runs Backstage software templates from their own repository, unchanged: conditional forms, Nunjucks skeletons, the built-in file steps and the GitHub steps. A preview lists every change first. Templates can also live in GitLab, and their steps can change GitLab, Gitea, Argo CD and Kubernetes once you give the connector access. `seikika template import` writes the portal's settings for them and lists what each one needs.

When the server refuses a connector's messages, its log now says why.

In an action's form, a typed name that only one entity has becomes that entity.
