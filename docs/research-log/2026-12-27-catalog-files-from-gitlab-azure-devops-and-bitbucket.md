---
date: 2026-12-27
---

# Catalog files from GitLab, Azure DevOps and Bitbucket

**Question.** Can a team whose repositories are on another host than GitHub fill a portal from its
catalog files and documents, as Backstage does?

**Answer.** Yes for GitLab, shown on a real server. For Azure DevOps Services and Bitbucket Cloud, reading
public repositories is shown on the real services, and tokens only on stand-ins. Azure DevOps Server and
Bitbucket Data Center have only met stand-ins. [Evidence table](../design/integration-evidence.md)

| Run | Result |
|---|---|
| `cargo test -p seikika-connector-git-files` | 61 passed, 1 ignored. The stand-ins answer as the vendors' documentation describes. Six tests of broken files, misspelled names and restarts run on checkouts and on each host |
| `code-hosts/gitlab.py`, GitLab CE 19.6.1 | PASS. 16 entity and 236 document records equal those of local checkouts |
| `code-hosts/portal.py`, the same server, `freshness: 5s` | PASS. 8 components keep their IDs and fields when the portal moves from checkouts to GitLab. A push arrived after 9 seconds. A revoked token removed nothing |
| `code-hosts/public.sh`, one public repository of each hosted service, at two commits that follow each other | PASS. Every file equals the clone: 41 and 42 files on GitLab.com, 6 and 6 on Bitbucket Cloud, 1 and 2 on Azure DevOps Services |

**Requests on GitLab.** The first read of 7 projects took 44 requests. With nothing changed it took 2: one for
all projects, and one for a project whose repository is disabled. After one page changed it took 12, of which
5 read files. With GitLab's own limit at 10 requests in 10 seconds, a read waited and ended after 20 seconds.

**What the real services showed that the documentation did not.**

- GitLab 19.6.1 answers `404 invalid revision or path Not Found` for a folder that does not exist. The first
  version took that for an unreadable repository.
- Azure DevOps answers a request for a repository without its project with a redirect to the sign-in page
  when the caller may see only the project. Requests now name the project.
- Azure DevOps answers a wrong personal access token on a public project as if none was sent, so a public
  project cannot show that a token works.

**Compared with Backstage.** Its discovery and processors were read at `3e3339e` (1.59.0-next.0), and not run.
It receives push events for these hosts, and Seikika polls. It needs Code Search to discover files on Azure
DevOps, and Seikika does not. It follows a `Location` or TechDocs folder at a web address in another
repository, and Seikika does not.

**Not run, and why.** Atlassian publishes time-limited licenses for Data Center so that Marketplace vendors
can test their apps. Whether this use is covered was unclear, so Bitbucket Data Center was not started. GitLab
CE is under the MIT license. The public repositories were read without an account, within each service's
limits for that.

**Sources.** [GitLab token scopes](https://docs.gitlab.com/security/tokens/access_token_scopes/),
[Azure DevOps rate limits](https://learn.microsoft.com/en-us/azure/devops/integrate/concepts/rate-limits),
[Bitbucket Cloud request limits](https://support.atlassian.com/bitbucket-cloud/docs/api-request-limits/),
[time-limited Data Center licenses](https://developer.atlassian.com/platform/marketplace/timebomb-licenses-for-testing-server-apps/),
[Backstage](https://github.com/backstage/backstage/tree/3e3339e).
