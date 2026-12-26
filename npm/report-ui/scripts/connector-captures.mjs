import { captureReports } from './capture-reports.mjs';
import { selectCaptures } from './select-captures.mjs';

const captures = [
  // Slug, fixture portal, entity, and the region a reader needs to inspect.
  ['github', 'examples/reference-portal', 'repository:checkout-web', '.rc-row', 'Branch protected'],
  ['git-files', 'examples/reference-portal', 'repository:payments-api', '.seikika-entity', 'Payments API'],
  ['gitlab', 'examples/nested-monorepo/.seikika', 'project:71', '.report-entity-details', 'Related entities'],
  ['scim', 'examples/reference-portal', 'group:checkout', '.seikika-entity', 'Checkout'],
  ['runner', 'packages/sarif/tests', 'py-lint:app/messy.py', '.rc-row', 'No findings'],
  ['workspace', 'examples/repo-portal-starter', 'doc:README.md', '.rc-row', 'Links resolve'],
  ['cloudflare', 'examples/service-catalog', 'service:seikika-demo', 'section', 'Recent deployments'],
  ['grafana', 'examples/service-catalog', 'service:seikika-demo', 'section', 'Grafana metrics'],
  ['argocd', 'examples/argocd', 'application:argocd.guestbook', '.rc-row', 'Delivery'],
  ['kubernetes', 'examples/kubernetes', 'workload:production/payments/Deployment/payments-worker', '.rc-row', 'Runtime'],
  ['http', 'examples/tool-panels', 'technology:force-push', '.rc-row', 'Radar advice'],
  ['singer', 'examples/singer', 'service:mailer', '.rc-row', 'Operable'],
  ['port', 'examples/port-federation', 'portentity:acme/service/team~2Fledger', '.rule', 'Assigned team'],
  ['backstage', 'examples/backstage-federation', 'component:initech/tps-reports', '.rc-row', 'group-catalog'],
  ['tokei', 'packages/languages/tests', 'unit:npm/services/web', 'section', 'What is in it, and what is it written in?'],
  ['federation', 'examples/github-org-federation', 'repository:seikika/no-codeowners', '.rc-row', 'Has codeowners'],
  ['assessments', 'packages/meta-scoring/tests', 'assessment:scorecard-quality/scorecard:meta-package-test/open-finding', 'section', 'Verdict'],
];
// Slugs as arguments capture only those: `node npm/report-ui/scripts/connector-captures.mjs github`.
await captureReports('connectors', selectCaptures(captures, process.argv.slice(2)));
