---
"seikika": minor
---

The Backstage-compatible API can answer as the Backstage it replaces. Set `deployment` on the `backstage` surface: entities keep the references they have in that Backstage, in every namespace and for people, and `spec` spells references as the descriptor does. Annotations, links, labels, custom metadata, extra `spec` fields and API definitions are served where Backstage has them. A page of `by-query` without a limit has 200 entities, as in Backstage, and `GET /locations` returns an empty list. A component keeps its relation to an API that Backstage names and could not load, so a client that asks who uses that API gets the same answer.

The Backstage package keeps the whole descriptor of every entity under `backstage`, except the annotations and labels of people. A domain has `subdomainOf`, and an API can depend on something. Two accounts with one email stay one person, whom both references find, and the log names them.

A personal access token with the `read` scope can use surfaces. Before, it got HTTP 403 there.
