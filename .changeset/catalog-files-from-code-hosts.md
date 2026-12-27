---
"seikika": minor
---

The git-files connector reads catalog files and documents from GitLab, Azure DevOps and Bitbucket.

- `host` chooses `gitlab`, `azure-devops`, `bitbucket-cloud` or `bitbucket-data-center`. Entities and IDs equal those of local checkouts. `url` names your own server.
- A read asks for the newest commit of each repository, then only for the files of repositories that have a new one. It waits when the host limits requests.
- A refused token, or an empty list of repositories, fails the read, and the portal keeps what it has.
- `repos`, `skipRepos`, `groups`, `projects` and `skipForks` choose repositories. Archived ones are left out.
