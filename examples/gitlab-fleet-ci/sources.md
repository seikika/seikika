# Choosing a CI fact source

The scorecard needs three facts about a project: its identity, the revision being judged,
and the scanner’s verdict or reason it could not decide. The place an operator runs
Seikika and the place it reads those facts are independent. A laptop can query the same
group inventory as a server. A repository checkout can supply a proposed change before
that change appears on the default branch.

| Source | What it establishes | Consequence for this audit |
| --- | --- | --- |
| Local workspace | The bytes a developer is editing, including uncommitted changes | Send the proposed root file to GitLab for linting in project context. The preview resolves includes from the remote default branch. To validate a complete candidate tree, commit it and call GitLab’s existing-configuration lint endpoint at its SHA. |
| Group projects and CI Lint APIs | Visible, active projects and GitLab’s own interpretation of the CI configuration at each SHA | The administrator needs one credential. One branch lookup and one lint request per nonempty project supply the score. The server can resolve project-local includes. |
| Repository files or Git blobs | The bytes at a known path and revision | A good fit for an offline scanner that understands those inputs. Seikika’s GitHub example enumerates trees and reads pinned workflow blobs for zizmor. Additional rule inputs, such as local actions and runner labels, can change an actionlint result. |
| Partial clone and sparse checkout | A local Git tree and a selected working set | Appropriate for tools that need sibling files or Git metadata. The operator still maintains a checkout or temporary tree per revision and must decide which paths the tool needs. |
| Code search | Matches indexed and visible to the search credential | An unmatched, unavailable or unindexed project can disappear. Enumerate the group to establish the campaign denominator. |

The GitLab source checks up to four projects concurrently. A rate-limited request with a numeric
`Retry-After` of at most 60 seconds gets one retry. Persistent errors produce an unknown for
that project. An inventory error fails the snapshot. The default CLI resync budget is 900 seconds
(`SEIKIKA_REPORT_CONNECTOR_TIMEOUT_SECS` overrides it). The served portal has a fixed
600-second deadline per full resync. Measure coverage, elapsed time and
rate limits on the tenant before selecting a refresh schedule. The acceptance scenario
exercises a group and subgroup. It does not measure thousand-project throughput.

GitLab’s lint verdict applies to the pinned project commit. Includes that refer to an external
moving ref still depend on that ref. GitLab resolves the CI language and includes. The connector
discards merged YAML and keeps diagnostics and the commit ID. Local and central scores use the
same rule. A proposed score has its own source and cannot make a failing central campaign pass.

[GitLab group projects](https://docs.gitlab.com/api/groups/#list-projects) ·
[GitLab branches](https://docs.gitlab.com/api/branches/) ·
[GitLab CI Lint contracts](https://docs.gitlab.com/api/lint/) ·
[GitLab Lint endpoint implementation](https://github.com/gitlabhq/gitlabhq/blob/master/lib/api/lint.rb) ·
[GitHub Trees API](https://docs.github.com/en/rest/git/trees) ·
[GitHub code search](https://docs.github.com/en/search-github/github-code-search/about-github-code-search) ·
[Git partial clone](https://git-scm.com/docs/partial-clone) ·
[git sparse-checkout](https://git-scm.com/docs/git-sparse-checkout)
