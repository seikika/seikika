---
date: 2026-11-26
pr: 153
commit: 198ea066d4
---

# GitHub organization score federation

- Ran the organization portal on Linux with the source CLI and Workspace connector, using the existing GitHub login and with `DATABASE_URL` and `GITHUB_APP_ID` unset. Matched all 13 repository identities and default-branch commits against GitHub inventory and `git ls-remote`. Compared the rule outcomes for all seven forks with their Seikika 0.2.1 ratchet baselines. The public variant contained 11 repositories.
- The three demonstration repositories stayed in the scorecard when the reader encountered an oversized README and an unused 32 MiB blob, malformed YAML and JSON, and forged silver results and a replacement rule. The parent scored each below bronze. Workspace connector tests covered pagination, empty repositories, truncated trees, symbolic links, and public inventory filtering. The organization portal passed all five standards assertions.
- Built the docs and Storybook with `pnpm docs:build` and passed the Chromium smoke test on the organization and repository report routes. Served the authenticated static report on loopback and opened its scorecard with all 13 entries and no external requests. The public site rendered the literal HTML marker as text, displayed healthy siblings beside a simulated unavailable repository, and refused to build from a snapshot containing private repositories. [Reproduction commands](../../examples/github-org-federation/README.md)
- Compared the federated workflow paths with GitHub's Contents API at each of the 13 commits. All 96 paths matched and had a zizmor score. Thirty reached gold and the audit returned 788 findings. The organization portal's ten assertions cover hygiene, workflow severity, and unavailable audits. All seven forks passed their repository ratchet before publishing their child snapshots.
- The federation browser test builds two child portals with identical definition and entity IDs, plus one child with a malformed snapshot. It verifies source isolation, scoped read access, action form choices, and a static preview with no write requests. [Reproduction commands](../../examples/github-org-federation/README.md)
- Compared the live loopback API with the offline report built from the same GitHub organization. The catalog, entity fields, scorecards and results, tracks, campaigns, child snapshots, and action list matched for 13 repositories, 96 workflows, and seven child publications. Both reads used the existing GitHub credential without a GitHub App or Postgres. The separate public docs report included 11 repositories and 92 workflows.
- Replayed the release checks on the seven pinned fork checkouts and confirmed
  command-level failures with modified release inputs. All seven checks reached
  ready on the pinned inputs, and each child rule and scorecard reached gold on
  fixtures and independent review. The parent replay loaded the seven child
  reports and reached gold in review for all eight parent rules and both parent
  scorecards. [Pinned checkouts and commands](../../examples/github-org-federation/README.md#verify-a-child-implementation)
