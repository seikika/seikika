// Each pair names a reader's decision and the evidence available to make it.
import type { ComponentProps } from 'astro/types';
import type { Icon } from '@astrojs/starlight/components';

type Use = [decision: string, evidence: string];
interface Profile {
  group: typeof groups[number];
  icon: ComponentProps<typeof Icon>['name'];
  uses: [Use, Use, ...Use[]];
  inputs: string;
  output: string;
  boundary: string;
  links: [string, string][];
}

export const groups = ['Code health', 'Delivery and review', 'Service operations', 'Developer tooling'] as const;

export const profiles: Record<string, Profile> = {
  'capability-coverage': {
    group: 'Code health', icon: 'list-format',
    uses: [
      ['Find a missed evaluation', 'A reviewer follows each missing path to the team and runner responsible for checking it.'],
      ['Verify a runner migration', 'An operator compares the same required paths before and after switching providers and sees how many files each engine evaluated.'],
    ],
    inputs: 'Git commit, team capability policy and trusted CI check-run bundles',
    output: 'Per-team file counts, runner and engine contributions, and missing paths',
    boundary: 'A clean file requires evidence of completed evaluation. A configured plugin or targeted file alone leaves the obligation open.',
    links: [['SARIF package', '/packages/sarif/'], ['Git tree inventory', 'https://git-scm.com/docs/git-ls-tree']],
  },
  'fixture-sensitivity': {
    group: 'Developer tooling', icon: 'puzzle',
    uses: [
      ['Find a missed rule change', 'A package author adds a fixture at a cutoff after seeing that a stricter check changed no decisions.'],
      ['Repair a failing assertion', 'A reviewer separates an evaluation error from a test that explicitly rejected a changed decision.'],
    ],
    inputs: 'Local mutation records from a trusted replay command',
    output: 'One score per rule edit with a sample witness and assertion evidence',
    boundary: 'A rejection can come from another subject in the same fixture set. Review the expected decision separately.',
    links: [['Meta scoring', '/packages/meta-scoring/']],
  },
  'file-size': {
    group: 'Code health', icon: 'document',
    uses: [
      ['Stop oversized files from growing', 'A pull-request reviewer compares a changed file’s excess lines with the saved baseline to decide whether the change can land.'],
      ['Plan a refactor across the repository', 'A maintainer uses the campaign’s count of outstanding files and excess lines to choose where splitting a module will make the largest difference.'],
    ],
    inputs: 'Workspace file globs, exclusions and a line limit',
    output: 'Per-file line counts and a campaign measuring excess lines',
    boundary: 'A generated file can remain visible with a documented exemption. An excluded path is never measured.',
    links: [['Git', 'https://git-scm.com/']],
  },
  'pattern-count': {
    group: 'Code health', icon: 'magnifier',
    uses: [
      ['Retire a deprecated call', 'A migration owner uses match locations to direct developers to the remaining call sites and track the count down to zero.'],
      ['Keep an API behind its approved helper', 'A reviewer exempts the helper implementation and checks new matches in callers before accepting direct access.'],
    ],
    inputs: 'Workspace file globs, a regular expression and optional exemptions',
    output: 'Line numbers per file and a campaign counting matches',
    boundary: 'Matches are textual. For a rule that depends on syntax or code structure, use the Semgrep package.',
    links: [['Rust regex syntax', 'https://docs.rs/regex/latest/regex/#syntax'], ['Semgrep package', '/packages/semgrep/']],
  },
  sarif: {
    group: 'Code health', icon: 'list-format',
    uses: [
      ['Route an active finding to its author', 'A developer follows the SARIF rule ID, file and line to the code that needs repair and can rerun the configured tool.'],
      ['Choose how suppressions affect the gate', 'A standards owner inspects suppressed results and decides whether the baseline should count them with countSuppressed.'],
    ],
    inputs: 'Runner, a pinned scanner command and SARIF 2.1.0 output',
    output: 'Per-file findings, suppression state and a findings campaign',
    boundary: 'The scanner supplies the findings. Set the file scope explicitly when you need evidence for clean files.',
    links: [['SARIF 2.1.0', 'https://docs.oasis-open.org/sarif/sarif/v2.1.0/sarif-v2.1.0.html'], ['Semgrep package', '/packages/semgrep/']],
  },
  semgrep: {
    group: 'Code health', icon: 'code-branch',
    uses: [
      ['Enforce a code-level convention', 'A maintainer supplies a Semgrep ruleset and uses the reported file, rule and line to request a specific change.'],
      ['Review inline exceptions', 'A reviewer inspects results marked suppressed before accepting a nosemgrep annotation. The package includes them in the findings count.'],
    ],
    inputs: 'Runner, Semgrep, a ruleset and a scan target',
    output: 'File-level findings and a campaign that includes suppressions',
    boundary: 'A file can disappear when Semgrep emits no results for it. The generic SARIF package has a separate suppression policy.',
    links: [['Semgrep', 'https://semgrep.dev/docs/'], ['SARIF package', '/packages/sarif/']],
  },
  shell: {
    group: 'Code health', icon: 'seti:shell',
    uses: [
      ['Fix a shell bug flagged in review', 'A script author uses the ShellCheck code and line number to locate a risky construct.'],
      ['Apply the repository’s formatting policy', 'A maintainer follows the shfmt command from a formatting failure even when ShellCheck passes.'],
    ],
    inputs: 'Runner, Python, ShellCheck and shfmt against selected scripts',
    output: 'Independent lint and formatting results for each script',
    boundary: 'Behavior requires a separate test. The setup guide shows how to run Bats in CI.',
    links: [['ShellCheck', 'https://www.shellcheck.net/'], ['shfmt', 'https://github.com/mvdan/sh'], ['Bats', 'https://bats-core.readthedocs.io/']],
  },
  'github-actions': {
    group: 'Delivery and review', icon: 'github',
    uses: [
      ['Pin a third-party action', 'A workflow owner traces a tag reference to the workflow that uses it and decides where to pin a commit.'],
      ['Investigate a failing pipeline', 'A CI maintainer compares a branch’s recent failure rate and consecutive failures before choosing which run history to investigate.'],
    ],
    inputs: 'Workflow files, zizmor, actionlint and optional GitHub run history',
    output: 'Workflow security, action pinning, reliability and speed scorecards',
    boundary: 'Local file checks work without run history. Reliability needs the GitHub connector and permission to read Actions runs.',
    links: [['GitHub Actions', 'https://docs.github.com/en/actions']],
  },
  'release-retrospective': {
    group: 'Delivery and review', icon: 'document',
    uses: [
      ['Find releases that still need review', 'Reconcile authorized release attempts against the retrospective audit to see who owes a review and when it is due.'],
      ['Decide what to change next time', 'Read the recorded delivery timings alongside the operator’s assessment of interventions, repairs and the previous action.'],
    ],
    inputs: 'An independent release roster, one NDJSON observation per attempt and saved assessments',
    output: 'Per-release coverage and three evidence-linked retrospective judgments',
    boundary: 'A timely, candid review can pass even when publication failed.',
    links: [['Assessment guide', '/operators/assessments/']],
  },
  languages: {
    group: 'Code health', icon: 'magnifier',
    uses: [
      ['Scope a toolchain change', 'A platform engineer opens a Language page to see which units contain it, and which are mostly written in it, before planning a compiler or linter upgrade.'],
      ['Route a directory to its standards', 'An operator reads each unit’s primary language and line counts to decide which standards package or reviewer group should own it.'],
    ],
    inputs: 'The tokei connector over a checkout, with optional directory globs as units',
    output: 'Line counts on the portal’s Language entities, and on the Unit for each directory you name',
    boundary: 'Line counts measure size, not quality or ownership. A directory the core finds no unit for gets no counts.',
    links: [['tokei', 'https://github.com/XAMPPRocky/tokei'], ['Tokei connector', '/connectors/tokei/']],
  },
  'local-code-review': {
    group: 'Delivery and review', icon: 'approve-check-circle',
    uses: [
      ['Review the exact staged change', 'A developer creates a detached candidate, inspects the findings and records an attestation for the accepted diff.'],
      ['Audit a committed review', 'A maintainer compares the commit trailer with its first-parent and result trees to decide whether the final change needs another review.'],
    ],
    inputs: 'Git, the Python review helper and Open Code Review for the review step',
    output: 'A commit score showing whether the review trailer matches the committed diff',
    boundary: 'The trailer attests to a review of those trees. Checking it cannot establish the quality of the reviewer’s findings.',
    links: [['Open Code Review', 'https://github.com/alibaba/open-code-review']],
  },
  'open-code-review': {
    group: 'Delivery and review', icon: 'magnifier',
    uses: [
      ['Find code an AI reviewer never sees', 'A maintainer lists the languages, test files and generated files that Open Code Review skips or reviews against only its generic checklist.'],
      ['Add project rules without losing built-in ones', 'A reviewer owner checks that each rule in .opencodereview/rule.json matches files, merges with the language checklist and is compiled from the team’s standards.'],
    ],
    inputs: 'Runner, Python, Git, Open Code Review 1.14.9 and the built-in tokei counts',
    output: 'Per-language review coverage and per-rule effectiveness scorecards, and a rubric for the checklists',
    boundary: 'The report asks OCR how it would review each file and never calls a model, so it cannot measure the quality of the findings.',
    links: [['Open Code Review', 'https://github.com/alibaba/open-code-review'], ['tokei', 'https://github.com/XAMPPRocky/tokei']],
  },
  'openssf-scorecard': {
    group: 'Delivery and review', icon: 'padlock',
    uses: [
      ['Choose a supply-chain improvement', 'A repository owner follows the reason and details behind a low upstream score to the dependency or workflow that needs work.'],
      ['Challenge an unsupported gate', 'A policy owner inspects an inconclusive check before requiring it in CI. The report preserves an unknown result when local evidence is insufficient.'],
    ],
    inputs: 'Runner, a Git checkout and a pinned OpenSSF Scorecard binary',
    output: 'Per-check scores, upstream explanations and a campaign tracking points short of ten',
    boundary: 'Local mode can only measure what the tracked checkout exposes. Some upstream checks need live repository data.',
    links: [['OpenSSF Scorecard', 'https://scorecard.dev/']],
  },
  infrastructure: {
    group: 'Service operations', icon: 'server',
    uses: [
      ['Decide whether a stack can advance', 'A release reviewer checks that the observed preview and resource policy apply to the enrolled target and source revision.'],
      ['Identify a recovery evidence gap', 'A service owner checks the recovery scorecard for durable infrastructure and schedules a drill when the recovery receipt is missing or stale.'],
    ],
    inputs: 'Runner, target inventory and versioned observations from native infrastructure tools',
    output: 'Per-stack release controls and a recovery scorecard for durable targets',
    boundary: 'A missing receipt leaves controls unknown. Enforcing the decision needs a protected CI job and baseline.',
    links: [['Open Policy Agent', 'https://www.openpolicyagent.org/docs']],
  },
  backstage: {
    group: 'Service operations', icon: 'list-format',
    uses: [
      ['Apply one standard to every Backstage deployment', 'A platform engineer includes the package once, declares one Backstage connector entry per deployment, and scores every Component, API or System on one scorecard, whichever deployment catalogued it.'],
      ['Merge what two deployments catalogued twice', 'An operator reviews the aliases table to decide which entries from different deployments are the same thing. References follow the merge, so a component in one company is listed as a consumer of the API another company provides.'],
      ['Find one person across deployments', 'An engineer reads a team’s members as email logins. A person catalogued in two deployments is one User, a member of each team, so the engineer knows whom to ask.'],
    ],
    inputs: 'The Backstage connector, with one entry per Backstage deployment, and an optional reviewed aliases table',
    output: 'Domain, System, Component, API and Resource entities, and the reserved Group and User kinds, from every deployment',
    boundary: 'Entities from two deployments merge only where an alias or a shared email says so. The package binds the reserved Group and User kinds, so a portal that binds them itself cannot include it.',
    links: [['Backstage connector', '/connectors/backstage/'], ['Backstage system model', 'https://backstage.io/docs/features/software-catalog/system-model/']],
  },
  port: {
    group: 'Service operations', icon: 'list-format',
    uses: [
      ['Audit native Port scorecards', 'A platform steward reads each rule’s description and assigns repairs from the independently evaluated Port scorecard implementation results.'],
      ['Find ownership gaps across installations', 'A platform engineer compares team assignment on entities from each Port account and routes missing ownership to the appropriate catalog operator.'],
    ],
    inputs: 'Port catalog read credentials and one connector entry per installation',
    output: 'Catalog entities and independent scores for Port entities, blueprints, actions, and scorecards',
    boundary: 'The standards measure observed definitions and ownership. An operator chooses when to publish assessments back into Port.',
    links: [['Port API reference', 'https://docs.port.io/api-reference/port-api'], ['Federation example', 'https://github.com/seikika/seikika/tree/main/examples/port-federation']],
  },
  'service-catalog': {
    group: 'Service operations', icon: 'database',
    uses: [
      ['Find a service’s owner and runbook', 'An engineer follows the declared service identity to its accountable team, repository and operational links.'],
      ['Check evidence for one environment', 'An on-call engineer matches the runtime identity before using a Worker schedule, traffic split or Grafana sample to investigate the service.'],
    ],
    inputs: 'Checked-in service and environment declarations, with optional Cloudflare and Grafana observations',
    output: 'Linked Service and ServiceEnvironment entities in the catalog',
    boundary: 'Inventory establishes identity. A provider observation cannot create a declared environment or overwrite its Worker name.',
    links: [['Cloudflare Workers', 'https://developers.cloudflare.com/workers/'], ['Grafana', 'https://grafana.com/docs/grafana/latest/']],
  },
  'service-inventory': {
    group: 'Service operations', icon: 'database',
    uses: [
      ['Route a service question to its owner', 'A responder reads the team named in the checked-in declaration.'],
      ['Choose services for a production review', 'An operator uses the declared lifecycle to identify services marked production.'],
    ],
    inputs: 'Workspace connector and checked-in service declarations',
    output: 'Service entities with declared owners, lifecycle and optional repository references',
    boundary: 'The catalog describes the declarations in the checkout. Runtime observations are available in the full service catalog package.',
    links: [['Workspace connector', '/connectors/workspace/'], ['Service catalog', '/packages/service-catalog/']],
  },
  'repository-catalog': {
    group: 'Developer tooling', icon: 'github',
    uses: [
      ['Find the current source repository', 'A maintainer follows the link supplied by the configured forge.'],
      ['Keep references working after a rename', 'An operator keys service references by the forge instance and numeric repository ID.'],
    ],
    inputs: 'One configured GitLab or GitHub inventory connector',
    output: 'Repository entities with stable IDs, current paths and forge links',
    boundary: 'The catalog covers the inventory returned by the configured source. It supplies neither source access nor repository standards.',
    links: [['GitLab connector', '/connectors/gitlab/'], ['GitHub connector', '/connectors/github/']],
  },
  sre: {
    group: 'Service operations', icon: 'heart',
    uses: [
      ['Review production readiness', 'A release owner checks journey, paging, recovery and incident-response evidence before accepting a service for production.'],
      ['Triage a burning service objective', 'An on-call engineer reads the separately observed burn rate and timestamp to decide whether to investigate current health.'],
    ],
    inputs: 'Runner, a readiness adapter and an optional read-only health adapter',
    output: 'A readiness score for a service journey and separate health observations',
    boundary: 'A passing readiness check can coexist with a burning service objective. Read the health observation’s timestamp.',
    links: [['Prometheus', 'https://prometheus.io/docs/prometheus/latest/configuration/unit_testing_rules/']],
  },
  'pnpm-expo': {
    group: 'Developer tooling', icon: 'pnpm',
    uses: [
      ['Make workspace installs repeatable', 'A maintainer checks the package manager pin, root lockfile and frozen CI install before accepting a toolchain change.'],
      ['Resolve competing Expo build settings', 'A mobile developer inspects the paths recorded for conflicting EAS configurations before choosing the canonical app configuration.'],
    ],
    inputs: 'Workspace connector with jsWorkspace and selected expoApps paths',
    output: 'Separate pnpm workspace and Expo application scorecards',
    boundary: 'The package inspects CI wiring for Expo Doctor. Run Expo Doctor in the application’s CI to test the app.',
    links: [['Expo Application Services', 'https://docs.expo.dev/eas/'], ['pnpm', 'https://pnpm.io/']],
  },
  storybook: {
    group: 'Developer tooling', icon: 'storybook',
    uses: [
      ['Find projects missing a usable Storybook setup', 'A design-system maintainer checks project configuration and whether the project has stories before requesting coverage.'],
      ['Require accessibility checks in CI', 'A release owner checks the accessibility addon, failure policy and test wiring before depending on the project’s CI signal.'],
    ],
    inputs: 'Workspace connector with Storybook project globs and CI workflow files',
    output: 'A configuration, story coverage and CI scorecard for each Storybook project',
    boundary: 'These checks inspect project wiring. A passing configuration does not certify the accessibility of rendered components.',
    links: [['Storybook', 'https://storybook.js.org/docs']],
  },
  'meta-scoring': {
    group: 'Developer tooling', icon: 'puzzle',
    uses: [
      ['Find an untested standard', 'A package author inspects fixture coverage of a rule before other teams adopt it as a gate.'],
      ['Decide which reviews need repeating', 'A standards steward checks whether a recorded assessment still matches the current definition and rubric before trusting its verdict.'],
    ],
    inputs: 'Portal definitions, fixture assertions and review assessments from Workspace and Runner',
    output: 'Scorecards for definitions, fixture coverage and review freshness',
    boundary: 'Fixture coverage and a current review establish different things. Claims about adoption still need evidence from consumers.',
    links: [['Seikika assessments', '/operators/assessments/']],
  },
  'repo-adoption': {
    group: 'Developer tooling', icon: 'list-format',
    uses: [
      ['Find the next onboarding step', 'A repository owner traces a missing standards assignment to a file and checks the repair in the next report.'],
      ['Check a monorepo rollout', 'A platform team compares the root policy with completed work in each service and records any missing connector or duplicated check.'],
    ],
    inputs: 'Local portal name, languages inventory, portal description and a quoted implementation review',
    output: 'An advisory onboarding checklist for each local portal',
    boundary: 'File assignments show declared coverage. Operators verify execution, connector fit and maintenance in a review.',
    links: [['Meta scoring', '/packages/meta-scoring/'], ['Capability coverage', '/packages/capability-coverage/']],
  },
  'package-contract': {
    group: 'Developer tooling', icon: 'puzzle',
    uses: [
      ['Keep consumers’ configuration stable while a package changes', 'A package author finds each parameter, example or copy step that ties consumers to the adapter’s files, and moves it inside the package before the next release.'],
      ['Check a package before publishing it', 'A reviewer sees whether every parameter is typed, described and used, every example validates, and every retired parameter names its replacement.'],
    ],
    inputs: 'Each seikika-package.yaml with its fragments, README and public guide pages',
    output: 'A contract scorecard and an advisory review scorecard for each package',
    boundary: 'It reads files, so it sees examples in fenced YAML blocks and parameter use in fragments. Whether a parameter names an intent rather than a mechanism is a reviewer’s judgement, recorded as an assessment.',
    links: [['Semantic Versioning', 'https://semver.org/'], ['Hyrum’s law', 'https://www.hyrumslaw.com/']],
  },
  'task-runner': {
    group: 'Developer tooling', icon: 'list-format',
    uses: [
      ['Find the checks CI runs that contributors cannot', 'A maintainer reads each workflow command that has no task and adds one, so a local run and CI run the same thing.'],
      ['Require a task for each SDLC stage', 'An operator checks that validate, test and report each have a tagged task that runs the matching Seikika command before pointing agents at them.'],
    ],
    inputs: 'The mise, just, Task or package.json task listings, pull request workflows and agent instruction files',
    output: 'A scorecard for each task and one for each runner configuration',
    boundary: 'The listing needs the runner itself. A task that passes is well declared; whether its command does the right thing is up to the command’s own checks.',
    links: [['mise tasks', 'https://mise.jdx.dev/tasks/'], ['just', 'https://just.systems/man/en/'], ['Task', 'https://taskfile.dev/']],
  },
};
