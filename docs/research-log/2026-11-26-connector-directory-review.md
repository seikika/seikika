---
date: 2026-11-26
pr: 133
commit: bfde0a91bc
---

# Connector directory review

- Reviewed the operator path from directory to GitHub setup in Airbyte, Fivetran, Port, Backstage, and Grafana. Scored discovery, availability, setup, data coverage, and verification against the same rubric. [Connector directory research](../audits/connector-directory.md)
- Built the Seikika 0.2 CLI and all six first-party connector binaries with `cargo build --locked` and the corresponding `-p seikika-cli` and `-p seikika-connector-<name>` selections. Ran the manifest snippets and shell steps from the new guides in disposable directories with a minimal manifest. Workspace, Git files, and Runner returned the sample records as written. GitHub returned repository and code owners records against the reference portal's mock GitHub API. GitLab returned a group with its member and a project against a local GitLab API double. The GitHub and GitLab checks used test tokens.
- Ran `scripts/m4-acceptance.sh` with Postgres 16, OpenFGA, and Chromium. GitHub and Git files passed 13 and 10 protocol checks. SCIM provisioned the reference portal's users and groups, and the portal removed a user's group-based access after the provider sent a membership change. In an additional loopback run, configured separate provisioning and ingest tokens, checked that the portal received a mapped user, and verified that a write without the provisioning token returned HTTP 401.
- Built the documentation with `pnpm docs:build`. Checked the homepage and sidebar links, all six guides, Pagefind search, and copying the GitHub manifest example in Chromium at 390 and 1366 pixels. Reviewed the guides for prerequisites, expected records, recovery steps, and release availability using the [documentation style guide](../../npm/site/src/content/docs/maintainers/writing.md).
- Ran `cargo test --locked -p seikika-connector-workspace` and `seikika connector test --name workspace --portal portal -- target/debug/seikika-connector-workspace`. The collector tests cover a public guide, a missing guide, a hidden guide, a draft, and a route override. The portal fixtures check both outcomes of the bronze `public-guide` rule.
- Built the generated directory in a disposable checkout. Adding a public guide produced a card, while draft, hidden, and supplemental pages stayed outside the directory. Removing GitHub's guide made the CI ratchet fail on `public-guide`. The Pages smoke test compares the generated directory with the sidebar.
