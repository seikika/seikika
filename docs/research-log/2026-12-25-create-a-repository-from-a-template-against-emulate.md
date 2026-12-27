---
date: 2026-12-25
---

# Create a repository from a template against Emulate

**Question.** Can a new user preview, approve and create a repository from a portal, and then see it
in the catalog?

**Setup.** [examples/create-service](../../examples/create-service/README.md) with a locally built
`seikika serve` and `github` connector, Emulate 0.15.0 as GitHub, Chromium and Node 22.

| Check | Result |
|---|---|
| `node examples/create-service/acceptance.mjs --browser` | Passed. One person requests, another approves, and the catalog lists the service with its owner and template commit. The browser walk covers the same path |
| A taken name, or invalid inputs | The preview is blocked and nothing is created |
| The template branch moves before the approval | The run ends `preview_stale` and creates nothing |
| Restart the portal | The service is read back from GitHub |
| `npm --prefix scripts/github-emulate test` | 10 of 10 passed, 3 of them new |
| `seikika connector test --name github --portal examples/create-service` | 20 passed |

**What Emulate does not cover.** It has no `GET /orgs/{org}/repos`, so
`practice-github.mjs` answers that path from its repository search. No repository was created on
github.com. The app permissions in the guide, including `workflows` for templates that contain
GitHub Actions files, come from GitHub's documentation and were not exercised.

**Found on the way.** A page that is already open keeps the snapshot it loaded, so the requester
reloads the catalog to see the new service. The existing repository listing treats a 404 for the
organization as an empty list, so a misspelled organization looks like one with no repositories.
