---
"seikika": patch
---

A credential that loses access to a GitHub organization no longer empties the catalog: the `github` and `git-files` connectors fail the read. A service template whose tag is missing on GitHub.com is reported as not found. GKE sign-in asks for the scopes that Google's own plugin asks for. Notification email greets the mail server with the sender's domain. A failed sign-in request is logged with its cause.
