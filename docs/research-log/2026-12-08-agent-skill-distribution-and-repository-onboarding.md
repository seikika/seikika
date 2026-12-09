---
date: 2026-12-08
---

# Agent skill distribution and repository onboarding

Seikika's existing operator skills install from a Git subdirectory with the Skills CLI.
Microsoft APM installs the whole portable plugin for Copilot and individual skill directories
for Claude Code and Cursor. Claude Code installed the candidate from Seikika's Git marketplace
and found its MCP entry. Cursor's authenticated marketplace import still needs a consumer check.

## Distribution checks

| Surface | Trial on Linux | Result |
| --- | --- | --- |
| Skills CLI 1.10.1 | List `https://github.com/seikika/seikika/tree/main/plugins/seikika-operator` and install `seikika-authoring` and `skills-preflight` into a fresh project with `-a codex cursor -y` | Public Git source discovered the operator skills. A fresh project restored the two operator skills from the frozen lockfile. A local candidate install found all 65 operator skills and installed the repository skill with both hook templates. |
| Microsoft APM 0.40.0 | Install `seikika/seikika/plugins/seikika-operator` with `--target copilot`. Install the two selected operator skill subdirectories with `--target claude,cursor`. Repeat with `apm install --frozen`. | Each public Git install and frozen check passed. A whole portable plugin install targeting Claude and Cursor failed with APM's Copilot-only diagnostic. A declared local dependency on the candidate plugin created Copilot's marketplace registration. APM reports native loading limitations for linked worktrees and Copilot CLI 1.0.106. The trial verified deployment and lockfile integrity. A local install of the new repository skill deployed both templates and passed frozen verification. |
| Claude Code 2.1.337 | Add the local checkout root with `claude plugin marketplace add`. From an empty project, install `seikika-operator@seikika --scope project` and run `claude plugin details seikika-operator@seikika`. | The project enabled the 0.8.0 candidate. The component inventory listed 65 skills and one MCP entry. Both manifests passed strict validation, including the Claude directory profile for the plugin. |
| Cursor Agent 2026.12.04-3564be9 | Try `agent plugin marketplace add` against a Git copy of the candidate. Check the repository and per-plugin manifest paths against Cursor's schema reference. | The CLI required a signed-in account before marketplace import. The Cursor manifest points to the same skill and MCP files as the working Claude install. Cursor marketplace installation remains unverified. |
| Agent Plugins 1.0.0 and Agent Skills | Validate the portable manifests with JSON Schema and run `skills-ref validate` on both skill bundles. | Both schemas and all 66 skills passed. |

The previous operator launcher invoked `seikika mcp --dev --data`. Those flags are absent
from the released CLI. The shared MCP manifest now invokes `seikika mcp` with the installed CLI.
With a Seikika 0.8.0 reference portal serving fixtures and `SEIKIKA_AS=bob`, a client initialized
that stdio process and discovered 21 tools including `get` and `scorecard_status`.

Keep skill directories as the distribution source, pin a reviewed Git revision, and commit the
installer's lockfile. Native manifests supply marketplace discovery from the same repository.
The Claude directory and Cursor public marketplace have separate submission and review steps.
After the candidate is available at a public Git ref, verify the two marketplace routes and both
user skill install commands against that ref. [Skills CLI reference](https://github.com/vercel-labs/skills/blob/main/docs/commands.md) ·
[APM plugin support](https://microsoft.github.io/apm/consumer/install-plugins/) ·
[Claude publishing](https://code.claude.com/docs/en/plugins/publish) ·
[Cursor plugin manifest reference](https://cursor.com/docs/reference/plugins) ·
[Cursor submission](https://cursor.com/marketplace/publish)

## Repository checks

These are command and hook replays with the released Seikika 0.8.0 CLI and matching connectors.
They reuse existing benchmark environments and make no comparative claim about agent time,
success rates, or reviewer effort.

| Environment | Observed outcome |
| --- | --- |
| [Quickstart](../../npm/site/src/content/docs/start/quickstart.md) in a new Git repository | Preflight identified `docs/links-resolve`. The staged failure blocked a commit while an unstaged repair was present. A committed failure blocked a push to a bare local remote while an uncommitted repair was present. The repaired commit pushed and the strict CI ratchet passed. The documented pre-commit 4.7.0 local hook passed with a staged repair and failed with a staged broken link. |
| [Pre-edit lookup consumer](../../experiments/pre-edit-lookup/README.md) | `agent_trial.py prepare` created the fee consumer. The user skill's preflight recipe found `source-budget` owned by Platform and `fees-budget` owned by Billing for the same file. The repaired fee calculation passed the existing consumer unit test and baseline comparison. |
| [Out-of-box OpenFGA fork](../../experiments/out-of-box/README.md) at `7d89a5660535fb3dff316f6e3acc180fa452bd73` | Reused the pinned fork with the quickstart link scorecard. A required stage revealed an existing docs failure. An advisory plan kept this finding visible and let the initial baseline through. The pre-push ratchet rejected a newly planted README link, accepted the repair, and the strict CI ratchet matched the original baseline. |

The [repository workflow guide](../../npm/site/src/content/docs/agents/repository-workflow.mdx)
uses the staged-tree and outgoing-tip tests as the example. The docs build completed. Headless
Chromium exercised keyboard navigation, pointer selection and panel layout at desktop and mobile
widths. The public writing recipe returned gold with zero automated findings for the edited pages.

The maintainer portal validated 389 fixture messages. The pinned shell suite passed all 37
tests, and both hook templates scored clean in the shell editing portal. The full maintainer
ratchet with the usual `runner,github-actions` exclusions found zero regressions and generated
the updated baseline. The repository skill reached silver. Its paired agent eval evidence
remains open.
