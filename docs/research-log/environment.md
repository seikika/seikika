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
