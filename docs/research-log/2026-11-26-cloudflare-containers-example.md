---
date: 2026-11-26
pr: 142
commit: 0a21ea5a07
---

# Cloudflare Containers example

- Wrangler 4.168.0 built the example image and bundled the Worker with `wrangler deploy --dry-run`. The routing check exercised concurrent startup, request forwarding, and the public `/metrics` denial. Wrangler's local container driver could not connect to its Docker egress proxy in this environment.
- Ran the image directly with PostgreSQL 16 and OpenFGA 1.22.1. The non-root process read the portal, published `/readyz`, served the UI, and listed the fixture child's action for an authenticated operator.
- Served a parent portal over six local Git checkouts with PostgreSQL `sslmode=verify-full`. PostgreSQL reported TLS for Seikika and OpenFGA. The operator saw all six actions, the reader received HTTP 403 when previewing, and anonymous discovery received HTTP 401. The Git commit returned by a child action, its run record, the operator token, and the signing identity were checked across a restart with a fresh local state directory.
- Built the release and staged the seven-fork portal with the GitHub Actions deployment helper. Wrangler 4.168.0 bundled the Worker and built the image in a dry run. The local federation check discovered one action from each fork with no unreadable children. All seven fork branches passed their Seikika report workflows on GitHub.
- Ran the Workers Builds command from the example directory with the Cloudflare build environment variables. The pinned Rustup installer passed its checksum and bootstrapped Cargo in an empty directory. The release build staged the seven-fork portal, and locked Wrangler built the staging Worker and image in a dry run. Wrangler accepted the Preview Container configuration and its matching Durable Object binding. The repository ratchet passed. The hosted build and Preview still need a Cloudflare account connection and runtime secrets.
- Reproduced the missing Preview configuration error with Wrangler 4.168.0 and a fixture deploy-config redirect. The Preview command passed the configuration check, bundled the Worker, and reached a local API fixture when given the staged TOML path explicitly.
- Reproduced a cold Preview homepage request that waited 26 seconds before returning HTTP 503. A Worker routing fixture verified that concurrent requests share startup, the homepage can load once the HTTP server answers, and `/readyz` still reports pending federation. The Kubernetes fork's HTTPS partial clone checked out its configured portal branch with full commit history. The workspace connector's branch-following test passed.
- Validated staged Access configuration against the seven-fork portal. The fixture preserved production token authentication, enabled signed Access assertions for the Preview, and granted the configured login read access. The staging step rejected a partial Access configuration.
- Verified that the Preview staging step seeds the selected admin or viewer relation in the seven-fork portal and rejects a configuration with both roles set.
