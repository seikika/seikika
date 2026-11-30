import { captureReports } from './capture-reports.mjs';

const captures = [
  // Slug, fixture portal, entity, and the region a reader needs to inspect.
  ['github', 'examples/reference-portal', 'repository:checkout-web', '.sc-block', 'Branch protected'],
  ['git-files', 'examples/reference-portal', 'repository:payments-api', '.seikika-entity', 'Payments API'],
  ['gitlab', 'examples/nested-monorepo/.seikika', 'project:71', '.report-entity-details', 'Related entities'],
  ['scim', 'examples/reference-portal', 'group:checkout', '.seikika-entity', 'Checkout'],
  ['runner', 'packages/sarif/tests', 'py-lint:app/messy.py', '.sc-block', 'No findings'],
  ['workspace', 'examples/repo-portal-starter', 'doc:README.md', '.sc-block', 'Links resolve'],
  ['cloudflare', 'examples/service-catalog', 'service:seikika-demo', 'section', 'Recent deployments'],
  ['grafana', 'examples/service-catalog', 'service:seikika-demo', 'section', 'Grafana metrics'],
];
await captureReports('connectors', captures);
