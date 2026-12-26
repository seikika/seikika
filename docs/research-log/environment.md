# Environment constraints (cloud session, Nov 2026)

- **Blocked hosts** (proxy refused): backstage.io, docs.port.io, ocean.getport.io, docs.cortex.io,
  docs.opslevel.com, docs.getdx.com, warpstream.com, github.blog, agent-plugins.org, agentskills.io,
  modelcontextprotocol.io, docs.tilt.dev, developer.hashicorp.com, crates.io API.
- **What worked:**
  - `raw.githubusercontent.com` and shallow `git clone` of public GitHub repos.
  - `gh api search/*` (repositories, code, issues).
  - Web search for indexed excerpts.
- **Rule used throughout:** prefer primary sources, read from GitHub where the website is blocked.
  Label search-excerpt claims as secondary, and never fill a gap from memory without saying so.
- **Vendor documentation with a blocked website** (#562, December 2026; a session's network policy
  decides what it can reach). Where a vendor has no fallback, label the fact unverified from the start:

  | Vendor | Read instead |
  |---|---|
  | GitHub, Docker | `github/docs`, `docker/docs` |
  | GitLab | `gitlab-org/gitlab` on gitlab.com, under `doc/` |
  | Azure Container Registry | `Azure/acr`, and the `azure-cli` source |
  | Harbor, Quay, ORAS | `goharbor/website`, `quay/quay-docs`, `oras-project/oras-www` |
  | Amazon ECR | No usable docs repository: the user guide's is archived and empty. The `botocore` source shows the API |
  | Google Artifact Registry | No docs repository found. The gcloud SDK source shows the client's behavior |
  | JFrog Artifactory | No docs repository found. `jfrog/setup-jfrog-cli` shows the CI login |
