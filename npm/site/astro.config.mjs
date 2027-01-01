import { withStudy } from "./src/lib/reader-study.mjs";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { defineConfig } from 'astro/config';
import sitemap from '@astrojs/sitemap';
import starlight from '@astrojs/starlight';
import vue from '@astrojs/vue';
import { createProcessor } from './src/lib/markdown.mjs';
import routes from './src/data/site-routes.json' with { type: 'json' };
import { docsChannel, inventoryFile, readInventory, releaseProvides, stableRelease } from './src/lib/doc-availability.mjs';

process.env.SEIKIKA_DOCS_RELEASES ??= inventoryFile();
const channel = docsChannel();
const showData = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['distributed-inputs']);
const showNotifications = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['portal-notifications']);
const showSqlChecks = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['sql-checks']);
const showObservations = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['portable-observations']);
const showChart = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['helm-chart']);
const showRecovery = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['portal-recovery']);
const showInstances = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['several-instances']);
const showExpressions = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['expression-contract']);
const showBackstageTemplates = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['backstage-templates']);
const showTemplates = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['repository-templates']);
const showCatalogFiles = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['catalog-files']);
const showCodeHosts = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['code-hosts']);
const showBackstageMove = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['backstage-takeover']);
const showDocuments = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['entity-documents']);
const showChecks = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['snapshot-checks']);
const showProvisioning = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['scim-provisioning']);
const showSignIn = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['browser-sign-in']);
const showNamedReaders = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['named-readers']);
const showReservedKinds = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['reserved-kinds']);
const showAuditLog = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['audit-log']);
const showKubernetes = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['connector:kubernetes']);
const showPanels = channel === 'next' || releaseProvides(stableRelease(readInventory()), ['connector:http']);
const mountedNext = process.env.SEIKIKA_DOCS_CHANNEL === 'next';

const generated = new URL('./.generated/report.json', import.meta.url);
const reportData = process.env.SEIKIKA_REPORT_DATA ||
  (existsSync(generated) ? generated : new URL('../report-ui/fixtures/s4s.json', import.meta.url));

const publication = new URL('./.generated/reader-report.json', import.meta.url);
if (!mountedNext) {
  mkdirSync(new URL('./.generated/', import.meta.url), { recursive: true });
  const report = JSON.parse(readFileSync(reportData, 'utf8'));
  if (process.env.SEIKIKA_REPORT_DATA) report.editionNote ??= process.env.SEIKIKA_REPORT_EDITION;
  writeFileSync(publication, JSON.stringify(withStudy(report)));
}

export default defineConfig({
  site: 'https://seikika.com',
  base: mountedNext ? '/next' : '/',
  outDir: mountedNext ? './.generated/next' : './dist',
  cacheDir: `./node_modules/.astro-cache/${channel}`,
  markdown: { processor: createProcessor() },
  integrations: [
    vue(),
    sitemap({
      filter(url) {
        const path = new URL(url).pathname;
        return ![routes.report, routes.organization, routes.previousReport].some(root => path === root || path.startsWith(root + '/'));
      },
    }),
    starlight({
      title: 'Seikika',
      head: channel === 'next' ? [
        { tag: 'meta', attrs: { name: 'robots', content: 'noindex' } },
        { tag: 'link', attrs: { rel: 'sitemap', href: '/sitemap-index.xml' } },
      ] : [],
      description: 'Audit, test, and share the software standards your team relies on.',
      favicon: '/favicon.svg',
      logo: { light: './public/brand/lockup.svg', dark: './public/brand/lockup-on-ink.svg', alt: 'Seikika', replacesTitle: true },
      customCss: ['./src/styles/brand.css', './src/styles/reader-tasks.css'],
      components: {
        PageFrame: './src/components/ProjectPageFrame.astro',
        MarkdownContent: './src/components/GuideContent.astro',
        Search: './src/components/SiteSearch.astro',
      },
      social: [
        { icon: 'github', label: 'GitHub', href: 'https://github.com/seikika/seikika' },
      ],
      sidebar: [
        {
          label: 'Guides',
          items: [
            { label: 'Start', collapsed: true, items: [
              'start', ...(showCatalogFiles ? ['start/your-services'] : []), 'start/openclausespec', 'start/quickstart', 'start/install', 'start/run', 'start/portal',
              'start/versions', 'start/troubleshooting',
            ] },
            ...(showData ? [{ label: 'Collect and reuse data', collapsed: true, items: [
              'data', 'data/model',
              { label: 'Tutorials', items: ['data/learn', 'data/changes'] },
              { label: 'How-to guides', items: [
                'data/collect', 'data/snapshots', 'data/share', 'data/workers', 'data/trust',
                'data/refresh', 'data/diagnose',
              ] },
              { label: 'Reference', items: [
                'data/formats', 'data/plan', 'data/origins', 'data/grants', 'data/protocol',
                'data/derivation', 'data/compatibility',
              ] },
            ] }] : []),
            { label: 'Operators', collapsed: true, items: [
              'operators', 'operators/portal', 'operators/ratchets', 'operators/ci',
              ...(showObservations ? ['operators/observations'] : []),
              'operators/deploy', ...(showChart ? ['operators/deploy-kubernetes'] : []), ...(showInstances ? ['operators/instances'] : []), ...(showRecovery ? ['operators/recover'] : []), 'operators/observability', 'operators/security', 'operators/access',
              ...(showDocuments ? ['operators/documentation'] : []),
              ...(showChecks ? ['operators/permission-checks'] : []),
              ...(showNamedReaders ? ['operators/restricted-fields'] : []),
              ...(showAuditLog ? ['operators/audit-log'] : []),
              ...(showSignIn ? ['operators/browser-sign-in', 'operators/backstage-permissions'] : []),
              ...(showProvisioning ? ['operators/provisioning'] : []),
              ...(showKubernetes ? ['operators/kubernetes'] : []),
              ...(showPanels ? ['operators/tool-panels'] : []),
              'operators/secrets', 'operators/actions', ...(showTemplates ? ['operators/create-service'] : []), ...(showBackstageTemplates ? ['operators/backstage-templates'] : []), 'operators/federate-actions',
              ...(showNotifications ? ['operators/notifications'] : []),
              'operators/publish', 'operators/branding', 'operators/standards', 'operators/languages', 'operators/compiled-skills',
              'operators/compiled-skills/playground', 'operators/assessments',
              ...(showSqlChecks ? ['operators/github-agentic-workflows'] : []),
              'operators/surfaces', ...(showCatalogFiles ? ['operators/catalog-files', 'operators/catalog-files-upkeep'] : []),
              ...(showCodeHosts ? ['operators/code-hosts'] : []),
              ...(showBackstageMove ? ['operators/how-it-works', 'operators/migrate-from-backstage'] : []), 'operators/move-plugins',
            ] },
            { label: 'Package authors', collapsed: true, items: [
              'authors', 'authors/registries', 'authors/connectors', 'authors/portal-components', 'authors/connector-quickstart', 'authors/secrets',
            ] },
            { label: 'Users', collapsed: true, items: ['users', ...(showCatalogFiles ? ['users/your-component'] : []), 'users/actions', 'users/refresh'] },
            { label: 'Agents', collapsed: true, items: [{ autogenerate: { directory: 'agents' } }] },
            { label: 'Maintainers', collapsed: true, items: [{ autogenerate: { directory: 'maintainers' } }] },
          ],
        },
        { label: 'Examples', items: ['examples'] },
        {
          label: 'Federation',
          items: [
            { label: 'Find your organization', link: '/federation/' },
            { label: 'Playground', link: '/federation/playground/' },
            { label: 'Evolution simulator', link: '/federation/evolution/' },
            'concepts/federation',
            'concepts/federation-evolution',
          ],
        },
        { label: 'Philosophy', items: ['philosophy', 'philosophy/dissent', 'philosophy/change-without-a-coordinator', 'philosophy/meta-standard-rebellion', 'philosophy/agent-trials'] },
        {
          label: 'Reference',
          items: [
            { slug: 'reference', label: 'Reference overview' },
            'users/api', 'reference/mcp', 'start/cli', 'reference/sdks', 'reference/connector-protocol',
            'authors/npm', 'operators/manifest', ...(showReservedKinds ? ['reference/reserved-kinds'] : []), ...(showExpressions ? ['reference/expressions'] : []), 'reference/contracts',
          ],
        },
        {
          label: 'Connectors',
          items: [
            { label: 'Workbench', link: '/connector-sandbox/' },
            { label: 'Protocol tour', link: '/connector-sandbox/tour/' },
            { label: 'Fault lab', link: '/connector-sandbox/fault-lab/' },
            { autogenerate: { directory: 'connectors', collapsed: true } },
          ],
        },
        { label: 'Packages', items: [{ autogenerate: { directory: 'packages', collapsed: true } }] },
        { label: 'Concepts', items: [{ autogenerate: { directory: 'concepts' } }] },
        {
          label: 'Compare',
          // Listed by hand so the protocols group gets a label and follows the pages; add new compare pages here.
          items: [
            'compare', 'compare/backstage', 'compare/choosing', 'compare/backstage-setup', 'compare/port', 'compare/cortex', 'compare/opslevel',
            'compare/betterer', 'compare/openssf-scorecard', 'compare/dx-fabric',
            'compare/linters-and-formatters', 'compare/acknowledgments',
            { label: 'Connector protocols', items: [{ autogenerate: { directory: 'compare/protocols' } }] },
          ],
        },
        { label: 'Blog', items: [{ autogenerate: { directory: 'blog' } }] },
        { label: 'Demo', items: [{ autogenerate: { directory: 'demo' } }] },
      ],
    }),
  ],
});
