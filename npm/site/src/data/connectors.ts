export interface ConnectorProfile {
  name: string;
  family: string;
  runtime: 'in-image' | 'remote';
  headline: string;
  purpose: string;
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
    headline: 'Find the repositories that still need branch protection.',
    purpose: 'A team can own a service while its default branch still accepts unreviewed changes. Read branch protection and CODEOWNERS together so the person reviewing a repository can see both the gap and who can fix it.',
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
    ],
    kinds: ['repository','codeowners','installation','app','workflow-runs'],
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
    headline: 'Let teams publish service metadata where they review code.',
    purpose: 'The payments team already maintains a Backstage descriptor in Git. Read its title, lifecycle and owner claim into the portal, and keep the repository as the place the team edits them.',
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
    headline: 'Trace a project through its GitLab namespace.',
    purpose: 'Several teams can use the same short project name. Keep the numeric project identity and the full group path so an engineer can follow a project to its subgroup even in a deeply nested organization.',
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
    headline: 'Find a broken runbook link before the next on-call handoff.',
    purpose: 'A README can pass review even when the runbook it links to has moved. Read the checkout, map broken links to a document and show the missing path on the repository’s docs scorecard.',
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
      ['Federation', 'Read child portal declarations or select the GitHub organization mode to inventory repositories.'],
    ],
    kinds: ['doc','file','repo','crate','workflow','action-ref','betterer','skill','connector','dependency','agent-doc','plugin','package-json','standard-package','json-schema','example','site-page','assessment','js-workspace','expo-app','storybook','portal','federated-repo','federated-workflow','Configured data kinds'],
    upstream: 'Local checkout, cloned child repositories or GitHub organization',
    sync: 'Full read. Refresh by ID for advertised refresh kinds. Betterer uses resync.',
    story: 'Repair a missing runbook link',
    caption: 'The README fails Links resolve. The rule names docs/runbook.md, the path a maintainer can restore or correct.',
    fixture: 'examples/repo-portal-starter',
  },
  runner: {
    name: 'Runner',
    family: 'Repository standards',
    runtime: 'in-image',
    headline: 'Carry a lint finding from CI to the line that needs a fix.',
    purpose: 'A failing lint job tells the author that a check failed. Runner can preserve the file, rule, line and command so the author can reproduce one finding from the portal.',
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
  scim: {
    name: 'SCIM',
    family: 'Identity',
    runtime: 'remote',
    headline: 'Make a team membership change visible in the portal.',
    purpose: 'When someone rotates off checkout, the identity provider already knows. Receive its next group update and use the resulting membership in the portal’s authorization model.',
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
    headline: 'See which Worker version is taking production traffic.',
    purpose: 'A deploy can succeed while most traffic still goes to the previous version. Attach the Worker’s rollout history to the service environment so an on-call engineer can read the split before investigating a release.',
    technology: [
      ['Cloudflare Workers', 'https://developers.cloudflare.com/workers/'],
      ['Gradual deployments', 'https://developers.cloudflare.com/workers/configuration/versions-and-deployments/gradual-deployments/'],
    ],
    flow: ['Worker deployments', 'worker-deployments record', 'Production rollout history'],
    capabilities: [
      ['Service catalog', 'Join the observed Worker by name to a declared service environment.'],
      ['Rollout inspection', 'Read the last five deployments, creation times, version IDs and traffic percentages.'],
    ],
    kinds: ['worker-deployments'],
    upstream: 'Cloudflare Workers Deployments API v4',
    sync: 'Full read of configured Workers or refresh one target by ID.',
    story: 'Read an 80/20 production rollout',
    caption: 'At the fixture snapshot, the newer deployment assigns 80% to one version and 20% to the other. The previous deployment assigned 100% to one version.',
    fixture: 'examples/service-catalog',
  },
  grafana: {
    name: 'Grafana',
    family: 'Service operations',
    runtime: 'in-image',
    headline: 'Read a service metric without losing what a missing series means.',
    purpose: 'An on-call engineer needs to know whether a collector measured zero or stopped reporting. Put selected instant queries on the service page and keep a link to the dashboard for the investigation.',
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
};
