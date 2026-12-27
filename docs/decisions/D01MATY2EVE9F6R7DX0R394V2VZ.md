---
id: D01MATY2EVE9F6R7DX0R394V2VZ
decided: 2026-12-27T05:20:00Z
---

# One connector reads catalog files from every code host

## Context and Problem Statement

This is operator work, top-down, about a tool: the Git files connector. It was decided in a coding session and awaits
the owner's review in the pull request.

Seikika read catalog files and documents from GitHub or local checkouts only. A team on GitLab, Azure DevOps or
Bitbucket had to keep checkouts up to date itself, which Backstage does not ask of it.

## Considered Options

- **A connector for each host** would repeat the rules for access that `orgFrom` carries.
- **Files in the GitLab connector** would serve one host.
- **Cloning every repository** needs git, disk and a longer first read, and serves every host alike. It is the fallback
  if these APIs fail us.
- **Code Search on Azure DevOps**, which Backstage uses, is an extension that a server may lack, and its index lags
  behind pushes.

## Decision Outcome

1. `host` in the Git files connector chooses the code host. What a descriptor, a document or a broken file means stays
   in one place, so all hosts give the same entities. A host only answers four questions: which repositories, which
   newest commit, which files under a folder, and one file.
2. Each read asks for the newest commits, and reads files only where one is new. All of a repository is read at one
   commit.
3. Only a host's own answer that a file does not exist makes it missing. A refused token, a sign-in page, half an
   answer or an empty list of repositories fails the read, and the portal keeps what it has.
4. The connector polls. It asks for no permission to add webhooks, and a portal needs no address that the host can
   reach.
5. A token is read from the host's own variable or `token`. The variable of another host is never used.
6. What the portal keeps for a restart holds only for the same host, server and choice of repositories. After a change,
   it still says which repository holds each entity.
7. GitHub keeps its own path through the contents API for now.

## Consequences

A team moves from checkouts to its host by changing settings, and entity IDs stay. A change arrives within `freshness`,
later than a webhook would bring it.

## Confirmation

On GitLab 19.6.1 the entities and documents equal those of local checkouts, and edits, removals, renames, revoked
tokens and GitLab's own limit behave as decided. Public repositories on GitLab.com, Azure DevOps Services and Bitbucket
Cloud equal their clones. Bitbucket Data Center, Azure DevOps Server, and tokens of Azure DevOps and Bitbucket ran only
against stand-ins. The connector's tests of broken files, misspelled names and restarts run against every host's
stand-in. [Method and results](../research-log/2026-12-27-catalog-files-from-gitlab-azure-devops-and-bitbucket.md)

Reopen when a team needs changes sooner than its host's request limit allows, or when somebody tries a host that only
stand-ins have answered for.
