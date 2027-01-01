type UseCase = { title: string; decision: string; evidence: string };

export interface ConnectorProfile {
  name: string;
  family: string;
  runtime: 'in-image' | 'remote';
  headline: string;
  purpose: string;
  useCases: [UseCase, UseCase, ...UseCase[]];
  technology: [string, string][];
  flow: [string, string, string];
  capabilities: [string, string][];
  kinds: string[];
  upstream: string;
  sync: string;
  story: string;
  caption: string;
  fixture: string;
}

export const connectors: Record<string, ConnectorProfile> = {
  github: {
    name: 'GitHub',
    family: 'Source control',
    runtime: 'in-image',
    headline: 'Repository governance and app access',
    purpose: 'Start with a repository. Who owns the code, which apps have access and what happened the last time a workflow ran? GitHub supplies separate records for each question.',
    useCases: [
      {
        title: 'Prioritize unprotected branches',
        decision: 'A repository maintainer checks the default branch protection flag alongside CODEOWNERS to decide which team to ask for a review rule.',
        evidence: 'examples/reference-portal/seikika.yaml',
      },
      {
        title: 'Review installed apps',
        decision: 'An organization administrator checks which repositories their token can see for an installation and compares the app with the approved list before requesting removal or an exception.',
        evidence: 'examples/reference-portal/seikika.yaml',
      },
      {
        title: 'Investigate an unreliable workflow',
        decision: 'A CI maintainer checks the failure streak and failed run links for a workflow before deciding which runs to investigate.',
        evidence: 'packages/github-actions/tests/fixtures/github-actions.ndjson',
      },
    ],
    technology: [
      ['GitHub', 'https://github.com/'],
      ['CODEOWNERS', 'https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-code-owners'],
      ['GitHub Actions', 'https://docs.github.com/en/actions'],
    ],
    flow: ['Default branch + CODEOWNERS', 'Repository fields', 'Ownership scorecard'],
    capabilities: [
      ['Ownership', 'Check a catalog owner claim against the team responsible for the descriptor.'],
      ['App review', 'Join an installation to the repositories it can reach and compare the app with an approved list.'],
      ['Workflow health', 'Read a bounded window of runs for a named repository and branch.'],
      ['Repository creation', 'Create a repository from a versioned template after a preview and an approval.'],
    ],
    kinds: ['repository','codeowners','installation','app','workflow-runs','repository-template','generated-repository'],
    upstream: 'GitHub.com or an Enterprise Server REST API root',
    sync: 'Full read and refresh by ID. Installations also accept a selector.',
    story: 'Review an unprotected default branch',
    caption: 'Checkout has an owner. Its ownership score stays at bronze because the default branch is unprotected.',
    fixture: 'examples/reference-portal',
  },
  'git-files': {
    name: 'Git files',
    family: 'Source control',
    runtime: 'in-image',
    headline: 'Service descriptors and repository file checks',
    purpose: 'Keep service descriptions beside the code they describe. The connector reads them into the catalog and can also tell you which repositories lack a required file.',
    useCases: [
      {
        title: 'Find the team for a service',
        decision: 'A service owner maps a Backstage descriptor’s owner claim. The reference portal checks that claim against CODEOWNERS before directing a reader to the team.',
        evidence: 'examples/reference-portal/seikika.yaml',
      },
      {
        title: 'Find repositories missing a README',
        decision: 'A maintainer enables split mode and includes README.md in the file check. The repository’s hasReadme field identifies where to add onboarding instructions.',
        evidence: 'examples/acme-live/seikika.yaml',
      },
      {
        title: 'Read a service’s documentation',
        decision: 'An engineer opens the TechDocs pages and OpenAPI operations a repository already has, from its catalog entry or a search. Someone who cannot view the entry cannot find its pages.',
        evidence: 'examples/backstage-docs/seikika.yaml',
      },
      {
        title: 'Discover APIs by system',
        decision: 'An engineer uses the API descriptor’s system relation and lifecycle to find the interface to evaluate before building a new integration.',
        evidence: 'examples/acme-live/seikika.yaml',
      },
    ],
    technology: [
      ['Git', 'https://git-scm.com/'],
      ['Backstage catalog format', 'https://backstage.io/docs/features/software-catalog/descriptor-format/'],
      ['GitHub Contents API', 'https://docs.github.com/en/rest/repos/contents'],
    ],
    flow: ['catalog-info.yaml', 'catalog-info record', 'Payments API in the catalog'],
    capabilities: [
      ['Catalog mapping', 'Map descriptor fields onto existing entities. A portal can require separate evidence before applying the owner.'],
      ['Multi-document YAML', 'Split five supported Backstage kinds into separately addressable records.'],
      ['File presence', 'In split mode, check selected paths such as README.md alongside descriptors.'],
    ],
    kinds: ['catalog-info','component','api','system','domain','resource','file'],
    upstream: 'Local repository directories or GitHub Contents API',
    sync: 'Full read and refresh by external ID.',
    story: 'Trace the owner on a service page',
    caption: 'Payments API displays a verified owner. The descriptor supplies the claim and GitHub CODEOWNERS supplies the authority.',
    fixture: 'examples/reference-portal',
  },
  gitlab: {
    name: 'GitLab',
    family: 'Source control',
    runtime: 'in-image',
    headline: 'Project discovery and group membership',
    purpose: 'Follow a GitLab project back through its parent groups. The connector reads the full project path, the group hierarchy and each group’s direct members.',
    useCases: [
      {
        title: 'Locate a project in a subgroup',
        decision: 'An engineer follows a project’s namespace and parent groups to find the right project when several groups use the same short name.',
        evidence: 'examples/nested-monorepo/.seikika/seikika.yaml',
      },
      {
        title: 'Choose an approval group',
        decision: 'A release operator filters direct members with minAccess, then maps the release group into portal policy to determine who can approve a change.',
        evidence: 'examples/federated-actions/gitlab-org/seikika.yaml',
      },
    ],
    technology: [
      ['GitLab', 'https://about.gitlab.com/'],
      ['Groups API', 'https://docs.gitlab.com/api/groups/'],
      ['Group members API', 'https://docs.gitlab.com/api/group_members/'],
    ],
    flow: ['Projects + subgroups', 'Project.namespace', 'Parent group chain'],
    capabilities: [
      ['Catalog relations', 'Map the project namespace and each subgroup’s parent to navigable entities.'],
      ['Access policy', 'Map direct members above a chosen access level into a group that portal policy can use.'],
    ],
    kinds: ['group','project'],
    upstream: 'GitLab.com or self-managed GitLab API v4',
    sync: 'Full read and refresh by external ID.',
    story: 'Find the group behind the store project',
    caption: 'Project 71 keeps its full path and links to the platform subgroup under payments.',
    fixture: 'examples/nested-monorepo',
  },
  workspace: {
    name: 'Workspace',
    family: 'Repository standards',
    runtime: 'in-image',
    headline: 'Repository documentation and package inventory',
    purpose: 'Point the connector at a checkout to see which packages a team maintains, what they depend on and how the documentation scores.',
    useCases: [
      {
        title: 'Repair a broken runbook link',
        decision: 'An on-call maintainer looks at the source document and missing relative path to decide which link or file to repair.',
        evidence: 'examples/repo-portal-starter',
      },
      {
        title: 'Inventory direct Rust dependencies',
        decision: 'A platform maintainer enables the dependency collector to compare a direct dependency’s declared requirement with its locked versions before planning an upgrade.',
        evidence: '.seikika/seikika.yaml',
      },
    ],
    technology: [
      ['Git', 'https://git-scm.com/'],
      ['Cargo metadata', 'https://doc.rust-lang.org/cargo/commands/cargo-metadata.html'],
      ['GitHub Actions', 'https://docs.github.com/en/actions'],
      ['Betterer', 'https://phenomnomnominal.github.io/betterer/'],
    ],
    flow: ['README.md links', 'doc.brokenLinks', 'Docs with working links'],
    capabilities: [
      ['Repository standards', 'Measure file size, links and declared patterns against a checkout.'],
      ['Package inventory', 'Read workspace members and manifests to score each crate or package.'],
    ],
    kinds: ['doc','file','repo','crate','workflow','action-ref','betterer','dependency','package-json','js-workspace','expo-app','storybook','Configured data kinds'],
    upstream: 'Local checkout; Cargo metadata for crate records',
    sync: 'Full read. Refresh by ID for advertised refresh kinds. Betterer uses resync.',
    story: 'Repair a missing runbook link',
    caption: 'The README fails Links resolve. The rule names docs/runbook.md, the path a maintainer can restore or correct.',
    fixture: 'examples/repo-portal-starter',
  },
  federation: {
    name: 'Federation',
    family: 'Organization standards',
    runtime: 'in-image',
    headline: 'Child portals and organization repositories',
    purpose: 'Teams can keep their own portals alongside their code. A parent portal discovers them locally, through Git remotes or across a GitHub organization. From there you can share standards, run child actions and score repositories that have yet to adopt a portal.',
    useCases: [
      {
        title: 'Select repositories for a standards rollout',
        decision: 'An organization operator inventories repositories with the GitHub organization mode and reads which already publish a portal before choosing the ones to bring into the rollout.',
        evidence: 'examples/github-org-federation/public-connector.yaml',
      },
      {
        title: 'Ask a team for a code owner',
        decision: 'An organization operator opens a repository that fails Has codeowners, reads where the connector looked for a CODEOWNERS rule, and asks the owning team to add one.',
        evidence: 'examples/github-org-federation/fixtures/github-org.ndjson',
      },
      {
        title: 'Run an action in a child portal',
        decision: 'A parent portal’s operator lists the actions each child portal declares, from its portal record, and runs one in the child that owns it.',
        evidence: 'examples/federated-actions/org/seikika.yaml',
      },
    ],
    technology: [
      ['GitHub REST API', 'https://docs.github.com/en/rest'],
      ['Git', 'https://git-scm.com/'],
      ['zizmor', 'https://github.com/zizmorcore/zizmor'],
    ],
    flow: ['GitHub organization', 'federated-repo', 'Repository basics scorecard'],
    capabilities: [
      ['Federation', 'federation.children declares this connector for a parent portal: child checkouts are read in place or cloned and kept at their branch.'],
      ['Organization scorecards', 'Score README, LICENSE and CODEOWNERS on every visible default branch, without a checkout, and audit workflows offline with zizmor.'],
    ],
    kinds: ['portal', 'federated-repo', 'federated-workflow'],
    upstream: 'Child checkouts, Git remotes, or one GitHub organization through the REST API',
    sync: 'Full read, and refresh by ID for every kind it reports. Only the GitHub organization mode uses the network.',
    story: 'Ask a team for a code owner',
    caption: 'seikika/no-codeowners is at none on Repository basics: Has codeowners fails because no CODEOWNERS rule names a recognizable owner in .github/, the root or docs/.',
    fixture: 'examples/github-org-federation',
  },
  assessments: {
    name: 'Assessments',
    family: 'Review evidence',
    runtime: 'in-image',
    headline: 'Recorded judgements and their open findings',
    purpose: 'When a reviewer changes a rubric, which verdicts still hold? Every portal runs seikika-assessments to check saved reviews against the rubric and cited files. Each failed or unsure verdict gets its own finding.',
    useCases: [
      {
        title: 'Re-assess a stale review',
        decision: 'A maintainer reads rubricCurrent and the recorded subject hash on an assessment to see that the rubric or the subject changed since the review, and requests a new brief before trusting the verdict.',
        evidence: 'packages/meta-scoring/tests/fixtures/seikika-assessments.ndjson',
      },
      {
        title: 'Close an open finding',
        decision: 'A team lead lists the findings an assessment left, each with its criterion, reason and suggestion, and decides which to fix or contest first.',
        evidence: 'crates/seikika-connect/src/finding.rs',
      },
    ],
    technology: [
      ['YAML 1.2', 'https://yaml.org/spec/1.2.2/'],
      ['JSON Schema', 'https://json-schema.org/'],
    ],
    flow: ['assessments/*.yaml', 'assessment + finding', 'Assessment verdict page'],
    capabilities: [
      ['Reserved kinds', 'Feeds the Assessment kind the core declares in every portal, so a rubric’s verdicts reach the catalog without a mapping.'],
      ['Meta-scoring', 'Reports whether each record names its assessor, cites files that exist and suggests fixes, which the meta-scoring package scores.'],
    ],
    kinds: ['assessment', 'finding'],
    upstream: 'Assessment files in the portal’s checkout, validated against the schema compiled into the connector',
    sync: 'Full read of the configured globs, and refresh by ID.',
    story: 'Read why a scorecard review failed',
    caption: 'The open-finding review fails: 3 of 4 criteria pass, and One concern fails with the reviewer’s reason.',
    fixture: 'packages/meta-scoring/tests',
  },
  runner: {
    name: 'Runner',
    family: 'Repository standards',
    runtime: 'in-image',
    headline: 'Lint findings and test results',
    purpose: 'Keep running the linters and test tools your team knows. Choose a parser that preserves the details you need in the catalog, such as which findings a developer suppressed.',
    useCases: [
      {
        title: 'Triage an active lint finding',
        decision: 'A developer uses the SARIF file, line, rule and suppression state to choose a finding to fix and reproduce it locally.',
        evidence: 'packages/sarif/tests',
      },
      {
        title: 'Find a crate with failing tests',
        decision: 'A maintainer runs the cargo-test parser per workspace member and uses each crate’s test totals to choose which member to rerun.',
        evidence: '.seikika/seikika.yaml',
      },
    ],
    technology: [
      ['SARIF 2.1.0', 'https://docs.oasis-open.org/sarif/sarif/v2.1.0/sarif-v2.1.0.html'],
      ['Ruff', 'https://docs.astral.sh/ruff/'],
      ['Cargo', 'https://doc.rust-lang.org/cargo/'],
    ],
    flow: ['Ruff SARIF output', 'Per-file lint record', 'Finding + rerun command'],
    capabilities: [
      ['Scorecards', 'Count active findings per file and preserve which results the tool suppressed.'],
      ['Existing checks', 'Read records directly from NDJSON, use exit codes for pass/fail or parse Cargo test results.'],
    ],
    kinds: ['Job name','Kinds declared by NDJSON jobs'],
    upstream: 'Local executables and their configured output format',
    sync: 'Full read and refresh by ID. Per-crate jobs can rerun one Cargo member.',
    story: 'Reproduce a Ruff finding from the report',
    caption: 'The No findings rule points to line 3 of messy.py. Its active F401 finding is the unused os import.',
    fixture: 'packages/sarif/tests',
  },
  backstage: {
    name: 'Backstage',
    family: 'Organization standards',
    runtime: 'in-image',
    headline: 'Several Backstage catalogs, one set of standards',
    purpose: 'If each company keeps its own Backstage deployment, you can still apply one standard across them all. The connector reads each Catalog REST API without loading Backstage code or writing to the catalog. The Backstage package brings the components, APIs, systems, teams and people into one portal.',
    useCases: [
      {
        title: 'Score acquired catalogs against one standard',
        decision: 'A platform engineer at the acquiring company scores every component, whichever Backstage catalogued it, on one scorecard, and decides which teams to ask for an owner, a system or a retirement plan.',
        evidence: 'examples/backstage-federation/seikika.yaml',
      },
      {
        title: 'Find the people behind a team in another company',
        decision: 'An engineer opens a team from an acquired company and reads its members as email logins. A person catalogued in two deployments is one user, so the engineer sees that the same colleague belongs to both payments teams before deciding whom to ask.',
        evidence: 'packages/backstage/tests/catalog.test.yaml',
      },
      {
        title: 'Tell an outage from a removal',
        decision: 'An operator decides whether entities that are missing were removed from a Backstage or not read. A failed page, a refused token or an HTML answer fails the read and closes no snapshot, so a report names the deployment that failed and can skip it to report the others.',
        evidence: 'scripts/backstage-acceptance.sh',
      },
    ],
    technology: [
      ['Backstage software catalog', 'https://backstage.io/docs/features/software-catalog/'],
      ['Catalog REST API', 'https://backstage.io/docs/features/software-catalog/software-catalog-api/'],
      ['Backstage descriptor format', 'https://backstage.io/docs/features/software-catalog/descriptor-format/'],
    ],
    flow: ['Backstage Catalog REST API', 'backstage-component per deployment', 'Component on group-catalog'],
    capabilities: [
      ['Federation', 'Declare one connector entry per Backstage deployment. Each keeps its own snapshot and freshness, and the order of the entries decides whose claims win.'],
      ['Catalog mapping', 'The Backstage package maps every entry into Domain, System, Component, API, Resource, Group and User, and merges the duplicates you list in its aliases.'],
      ['People', 'Join users across deployments by email, including users that relations name and the entry does not read.'],
    ],
    kinds: ['backstage-api', 'backstage-component', 'backstage-domain', 'backstage-group', 'backstage-resource', 'backstage-system', 'backstage-user', 'backstage-<kind> for each kind added in config'],
    upstream: 'Backstage Catalog REST API under /api/catalog, with an optional bearer token; tested against a stand-in that serves responses captured from @backstage/plugin-catalog-backend 4.0.6',
    sync: 'Full read of the requested kinds, paged by Backstage’s cursor, or refresh of one entity by external ID.',
    story: 'Score three companies’ components against one standard',
    caption: 'Initech’s tps-reports stays at bronze on group-catalog: it has an owner, but In a system and Not deprecated fail because it has no system and its lifecycle is deprecated.',
    fixture: 'examples/backstage-federation',
  },
  port: {
    name: 'Port',
    family: 'Organization standards',
    runtime: 'in-image',
    headline: 'Port catalogs and self-service across installations',
    purpose: 'Two Port installations can each have a service called billing. Seikika keeps track of which installation owns each service so a confirmed request goes to the right one.',
    useCases: [
      {
        title: 'Route a self-service request to its Port installation',
        decision: 'A developer previews an action on a catalog entity, confirms the destination, and follows the Port run to its terminal state.',
        evidence: 'crates/seikika-connector-port/tests/contract.rs',
      },
      {
        title: 'Find a service without an accountable team',
        decision: 'A platform engineer uses the team assignment rule and the source installation label to route a missing ownership finding.',
        evidence: 'examples/port-federation/catalog.test.yaml',
      },
    ],
    technology: [
      ['Port REST API', 'https://docs.port.io/api-reference/port-api'],
      ['Port Ocean', 'https://github.com/port-labs/ocean'],
    ],
    flow: ['Port blueprint and entities', 'PortEntity per installation', 'Team assignment on Port entity ownership'],
    capabilities: [
      ['Federation', 'Every connector entry keeps its own catalog identity, snapshot, and credentials.'],
      ['Delegation', 'Bind Seikika actions to legacy Port actions or modern workflows and track their runs.'],
      ['Assessment', 'Evaluate Port entities, blueprints, self-service definitions, and native scorecards in Seikika.'],
    ],
    kinds: ['port-blueprint', 'port-entity', 'port-action', 'port-scorecard', 'port-run'],
    upstream: 'Port v1 REST API, with regional endpoints, machine credentials, and fixture-based contract verification',
    sync: 'Paged full catalog reads and refresh by entity or action run ID.',
    story: 'Trace a missing team assignment',
    caption: 'The team/ledger service has no team assignment in Acme’s synthetic Port catalog.',
    fixture: 'examples/port-federation',
  },
  scim: {
    name: 'SCIM',
    family: 'Identity',
    runtime: 'remote',
    headline: 'User directory and team access',
    purpose: 'Your identity provider sends users and groups to the portal. From release 0.21, it accepts what Entra ID and Okta send. Look people up by their directory details and use group membership to decide who gets access.',
    useCases: [
      {
        title: 'Find a colleague’s contact details',
        decision: 'An authorized directory reader looks up a login and uses the provisioned display name and email to contact the right person.',
        evidence: 'examples/reference-portal/seikika.yaml',
      },
      {
        title: 'Review access after a team change',
        decision: 'A team lead checks the group’s member logins and parent after the provider sends an update. The portal policy uses those relationships to decide access.',
        evidence: 'examples/reference-portal/authz/model.fga',
      },
    ],
    technology: [
      ['SCIM 2.0 protocol', 'https://www.rfc-editor.org/rfc/rfc7644'],
      ['SCIM resource schemas', 'https://www.rfc-editor.org/rfc/rfc7643'],
      ['OpenFGA', 'https://openfga.dev/'],
    ],
    flow: ['Provider sends Group', 'Member IDs → logins', 'Portal group membership'],
    capabilities: [
      ['Directory', 'Map user and group resources to catalog identities.'],
      ['Authorization', 'Use updated members and parent groups in the portal’s relationship tuples.'],
    ],
    kinds: ['user','group'],
    upstream: 'SCIM 2.0 Users and Groups with full resource updates',
    sync: 'Provider pushes changes and deletes. Replay users before groups after a restart.',
    story: 'Review who belongs to Checkout',
    caption: 'Checkout lists bob as a member and Payments as its parent. Each field names the idp connector as its source.',
    fixture: 'examples/reference-portal',
  },
  cloudflare: {
    name: 'Cloudflare Workers',
    family: 'Service operations',
    runtime: 'in-image',
    headline: 'Worker deployments and scheduled jobs',
    purpose: 'See how Cloudflare splits traffic between Worker versions. If a Worker runs on a schedule, turn on schedule collection to check when Cloudflare should invoke it.',
    useCases: [
      {
        title: 'Inspect a gradual rollout',
        decision: 'An on-call engineer checks the active deployment’s version IDs and assigned percentages before deciding which version to investigate.',
        evidence: 'examples/service-catalog/fixtures/cloudflare.ndjson',
      },
      {
        title: 'Audit a scheduled Worker',
        decision: 'A service owner compares the observed UTC cron expressions with the job’s intended cadence. An empty list after a successful read is a reason to check the trigger configuration.',
        evidence: 'examples/service-catalog/emulator.py',
      },
    ],
    technology: [
      ['Cloudflare Workers', 'https://developers.cloudflare.com/workers/'],
      ['Gradual deployments', 'https://developers.cloudflare.com/workers/configuration/versions-and-deployments/gradual-deployments/'],
    ],
    flow: ['Worker deployments', 'worker-deployments record', 'Production rollout history'],
    capabilities: [
      ['Service catalog', 'Join the observed Worker by name to a declared service environment.'],
      ['Schedule inventory', 'Read the configured UTC expressions per Worker when schedule collection is enabled.'],
      ['Rollout inspection', 'Read the last five deployments, creation times, version IDs and traffic percentages.'],
    ],
    kinds: ['worker-deployments','worker-schedules'],
    upstream: 'Cloudflare Workers Deployments and Schedules APIs v4',
    sync: 'Full read of configured Workers or refresh one target by ID.',
    story: 'Read an 80/20 production rollout',
    caption: 'At the fixture snapshot, the newer deployment assigns 80% to one version and 20% to the other. The previous deployment assigned 100% to one version.',
    fixture: 'examples/service-catalog',
  },
  tokei: {
    name: 'Tokei',
    family: 'Code inventory',
    runtime: 'in-image',
    headline: 'Lines of code per language and directory',
    purpose: 'Use the tokei library to count lines of code, comments and blank lines by language. Name the directories you want to compare and the languages package adds the counts to Language and Unit entities.',
    useCases: [
      {
        title: 'Scope a toolchain change',
        decision: 'A platform engineer opens a Language page to see which units are written in it and how many lines each holds, then decides which teams a linter or compiler upgrade affects.',
        evidence: 'packages/languages/tests/fixtures/tokei.ndjson',
      },
      {
        title: 'Choose standards by primary language',
        decision: 'An operator reads each unit’s primary language and its line counts to decide which standards package or reviewer group a directory belongs to.',
        evidence: 'packages/languages/tests/languages.test.yaml',
      },
      {
        title: 'Find code hidden in documentation',
        decision: 'A docs maintainer compares a language’s embedded lines, such as Rust blocks in Markdown, with its own lines to decide whether the examples need a doc-test job.',
        evidence: 'crates/seikika-connector-tokei/src/tests.rs',
      },
    ],
    technology: [
      ['Tokei', 'https://github.com/XAMPPRocky/tokei'],
      ['.gitignore patterns', 'https://git-scm.com/docs/gitignore'],
    ],
    flow: ['Files under root', 'language + code-unit', 'Language and Unit pages'],
    capabilities: [
      ['Languages package', 'Add the counts to the portal’s Language entities, and to the Unit for each directory you name.'],
      ['Kind extensions', 'Relate a language’s units to your own kinds, such as services or crates, under your namespace.'],
    ],
    kinds: ['language', 'code-unit'],
    upstream: 'The tokei 15 library, linked into the binary; no tokei executable',
    sync: 'Counts the whole root on each resync, or refreshes named languages and units by ID.',
    story: 'Find which services a TypeScript upgrade touches',
    caption: 'The web service’s unit is an npm package of 4 files, written mostly in TypeScript, with TSX beside it.',
    fixture: 'packages/languages/tests',
  },
  argocd: {
    name: 'Argo CD',
    family: 'Delivery',
    runtime: 'in-image',
    headline: 'GitOps sync status and a verified sync',
    purpose: 'Check the health and sync status of an Argo CD application before you start a sync. Seikika previews the action, waits for Argo CD to finish and checks that the application reports Synced at the resulting revision.',
    useCases: [
      {
        title: 'Find drift before a release',
        decision: 'A platform engineer lists the applications whose live resources differ from git, or whose last sync failed or was terminated, and decides which to sync or investigate before the release goes out.',
        evidence: 'examples/argocd/fixtures/argocd.ndjson',
      },
      {
        title: 'Sync with a checked result',
        decision: 'An application owner previews a sync, confirms the update and any prune it would make, and gets a run that succeeds only once Argo CD reports the application Synced at the new revision. A failed sync ends the run with Argo CD’s own message.',
        evidence: 'crates/seikika-connector-argocd/tests/connector.rs',
      },
    ],
    technology: [
      ['Argo CD', 'https://argo-cd.readthedocs.io/en/stable/'],
      ['Argo CD API', 'https://github.com/argoproj/argo-cd/blob/v3.2.0/assets/swagger.json'],
    ],
    flow: ['Argo CD Application', 'argocd-application', 'Delivery scorecard + sync action'],
    capabilities: [
      ['Self-service action', 'Preview a sync and its prune, run it, follow it as an argocd-sync record, and verify the application afterwards.'],
      ['Scorecards', 'Score applications on sync status, health and the last operation’s outcome.'],
    ],
    kinds: ['argocd-application', 'argocd-sync'],
    upstream: 'Argo CD REST API with an account token; tested against Argo CD 2.6.15',
    sync: 'Full read of the applications the token can see, or refresh one application or tracked sync by ID.',
    story: 'Sync an application that drifted',
    caption: 'The guestbook application fails In sync and Last sync succeeded: its last sync was terminated and git has moved on. It stays Healthy.',
    fixture: 'examples/argocd',
  },
  http: {
    name: 'HTTP',
    family: 'Service operations',
    runtime: 'in-image',
    headline: 'What your other tools know about each component',
    purpose: 'If a tool already exposes a JSON REST API, describe the request in your portal settings. Fetch a list for the catalog or look up one component when someone opens its page. Check the available packages first for tools you already use with Backstage.',
    useCases: [
      {
        title: 'See a service’s builds, incidents and errors in one place',
        decision: 'An engineer who is asked about a failing service opens its component, sees who is on call, whether the last build passed and which errors are new, and decides whom to ask first.',
        evidence: 'crates/seikika-connector-http/tests/fixtures/tools.json',
      },
      {
        title: 'Find radar advice that says no reason',
        decision: 'A platform team reads its tech radar from one JSON file, finds the entries that tell people to stop without saying why, and decides which to explain or remove.',
        evidence: 'examples/tool-panels/fixtures/tech-radar.ndjson',
      },
    ],
    technology: [
      ['Tech Radar file format', 'https://github.com/backstage/community-plugins/tree/main/workspaces/tech-radar'],
      ['Common Expression Language', 'https://cel.dev/'],
    ],
    flow: ['A tool’s JSON API', 'Record kinds you name', 'Component page or catalog'],
    capabilities: [
      ['Component page', 'Asks the tool about one component when someone looks. The answer is repeated for a minute and never stored.'],
      ['Catalog records', 'Reads a whole list, page by page, and stores it. A list that is cut short removes nothing.'],
      ['Backstage annotations', 'The tool packages find a component by the annotation its Backstage plugin reads.'],
      ['Read only', 'Sends GET requests to one address, and follows no redirect.'],
    ],
    kinds: ['github-run', 'gitlab-pipeline', 'jira-issue', 'pagerduty-on-call', 'sonarqube-quality', 'tech-radar-entry'],
    upstream: 'Any JSON REST API. Packages tested against GitHub, GitLab, SonarQube 26.12, Grafana 13.4.1 and Jenkins; PagerDuty, Sentry and Jira against stand-ins',
    sync: 'On demand for one key, or a full read.',
    story: 'Find radar advice that says no reason',
    caption: 'Force pushes to a shared branch fails Says why: the entry is on Hold without a reason.',
    fixture: 'examples/tool-panels',
  },
  kubernetes: {
    name: 'Kubernetes',
    family: 'Service operations',
    runtime: 'in-image',
    headline: 'What each component runs, and why it is failing',
    purpose: 'Follow a component to its workloads and pods with read-only cluster access. If your catalog already uses the Backstage Kubernetes plugin, the connector can use the same annotations.',
    useCases: [
      {
        title: 'Find why a service is failing',
        decision: 'A service owner opens the component and sees which of its workloads needs attention and why, such as a crash loop’s exit code or a missing Secret’s name, and decides whether to read the log, roll back or fix the configuration.',
        evidence: 'examples/kubernetes/fixtures/production.ndjson',
      },
      {
        title: 'Find images that can change on a restart',
        decision: 'A platform engineer scores every workload in a cluster on whether its images are pinned to a digest, and decides which teams to ask for a change first.',
        evidence: 'examples/kubernetes/seikika.yaml',
      },
    ],
    technology: [
      ['Kubernetes', 'https://kubernetes.io/'],
      ['Kubernetes API', 'https://kubernetes.io/docs/reference/using-api/api-concepts/'],
    ],
    flow: ['Deployments, jobs and pods', 'kubernetes-workload', 'Component page + Runtime scorecard'],
    capabilities: [
      ['Component page', 'Lists the workloads a label selector finds to whoever may view the component, with the time each cluster was read.'],
      ['Events, use and logs', 'Reads a workload’s events, CPU and memory from the cluster when someone opens it, and its logs where the operator allows them. Stores none of it.'],
      ['Backstage annotations', 'The Backstage package turns the Kubernetes ID, label selector, namespace and cluster annotations into the selection.'],
      ['Scorecards', 'Map the same records to a kind to score status, images or replicas.'],
    ],
    kinds: ['kubernetes-workload'],
    upstream: 'Kubernetes API with a service-account token, tested against k3s 1.34.1; EKS, GKE and AKS sign-in tested against stand-ins',
    sync: 'Full read of the namespaces it may list, or refresh workloads by ID.',
    story: 'Find a workload that keeps restarting',
    caption: 'The payments-worker workload fails Runs: its container keeps exiting, and last exited with code 3.',
    fixture: 'examples/kubernetes',
  },
  grafana: {
    name: 'Grafana',
    family: 'Service operations',
    runtime: 'in-image',
    headline: 'Service metrics and dashboard discovery',
    purpose: 'Check the dashboard and the numbers behind it separately. The connector looks up the dashboard for a service environment and queries Prometheus through Grafana.',
    useCases: [
      {
        title: 'Triage a delayed collector',
        decision: 'An on-call engineer compares the snapshot lag with the sample status and observation time to decide whether to investigate ingestion or a missing series.',
        evidence: 'examples/service-catalog/fixtures/grafana.ndjson',
      },
      {
        title: 'Check a dashboard handoff',
        decision: 'A service owner checks whether the declared dashboard UID resolves before putting its link in a handoff. A dashboard lookup returning 404 leaves the link empty even if metric queries succeed.',
        evidence: 'crates/seikika-connector-grafana/src/main.rs',
      },
    ],
    technology: [
      ['Grafana', 'https://grafana.com/oss/grafana/'],
      ['PromQL', 'https://prometheus.io/docs/prometheus/latest/querying/basics/'],
      ['OpenTelemetry service.name', 'https://opentelemetry.io/docs/specs/semconv/resource/service/'],
    ],
    flow: ['PromQL via Grafana', 'grafana-observation', 'Service metrics + dashboard'],
    capabilities: [
      ['Service catalog', 'Match the service name and dashboard UID to the declared environment.'],
      ['Metric interpretation', 'Preserve numeric zero, missing series and unusable query results as distinct outcomes.'],
    ],
    kinds: ['grafana-observation'],
    upstream: 'Grafana HTTP API with a Prometheus data source',
    sync: 'Full read of configured environments or refresh one target by ID.',
    story: 'Distinguish zero from missing telemetry',
    caption: 'The same fixture observation shows 12.5 s of lag, a missing metric and a measured zero. The dashboard link opens the longer investigation.',
    fixture: 'examples/service-catalog',
  },
  singer: {
    name: 'Singer',
    family: 'Data pipelines',
    runtime: 'in-image',
    headline: 'Records from any Singer tap',
    purpose: 'Run an existing Singer tap as it is. Choose a record kind for each stream. The adapter reads only, reports records it cannot place and closes a snapshot only after a complete, successful read.',
    useCases: [
      {
        title: 'Score an inventory a team already keeps',
        decision: 'A platform engineer reads the service list a team keeps as a CSV file through a CSV tap and scores it, to decide which services need an owner, a rotation or a runbook before the file is replaced.',
        evidence: 'examples/singer/fixtures/inventory.ndjson',
      },
      {
        title: 'Trust a deletion only from a complete read',
        decision: 'An operator decides whether a record that disappeared was removed upstream or missed by a tap that failed. The adapter closes a snapshot only when the tap exited cleanly and every record carried the read’s version, so a partial read never removes anything.',
        evidence: 'crates/seikika-connector-singer/tests/faults.rs',
      },
    ],
    technology: [
      ['Singer specification', 'https://github.com/singer-io/getting-started'],
      ['Meltano Singer SDK', 'https://github.com/meltano/sdk'],
    ],
    flow: ['Singer tap stream', 'kind named in config', 'Catalog entities + scorecards'],
    capabilities: [
      ['Standard slot', 'Use one of the hundreds of existing Singer taps, with its own config file, without writing a connector.'],
      ['Safe resyncs', 'Close a snapshot only after a clean, complete read, and keep a stream’s bookmark as its cursor only from a clean exit.'],
    ],
    kinds: ['service (one kind per mapped stream, named in config)'],
    upstream: 'Any Singer tap run as a subprocess; tested with MeltanoLabs tap-csv 1.2.0 on Singer SDK 0.54.9, and with replay and fault-injection taps',
    sync: 'Full read of the mapped streams, or an incremental read from each stream’s bookmark where the catalog allows it. No refresh by ID.',
    story: 'Score a service inventory kept in a spreadsheet',
    caption: 'The Mailer service has no owner, rotation or runbook in the inventory file, so it fails all three Operable rules.',
    fixture: 'examples/singer',
  },
};
