import assert from 'node:assert/strict';
import test from 'node:test';
import { commands, labels, mentioned, normalize, promisedPasses, unnamedPortal } from './example-pages.lib.mjs';

const page = `Run it. Prints \`12 passed, 0 failed\`.

\`\`\`sh
seikika test packages/demo/tests
seikika run sync --entity application:argocd.shop \\
  --confirm <token>
echo done
\`\`\`

Open **Catalog → Service → Shop** and read **Owner’s claim** on \`service:shop\`.
`;

test('reads the commands a page prints, across continued lines', () => {
  assert.deepEqual(commands(page), [
    ['test', 'packages/demo/tests'],
    ['run', 'sync', '--entity', 'application:argocd.shop', '--confirm', '<token>'],
  ]);
});

test('finds a command that would use the portal of the checkout', () => {
  assert.deepEqual(commands(page).map(unnamedPortal), [false, true]);
  assert.equal(unnamedPortal(['run', 'sync', '--portal', 'examples/argocd']), false);
});

test('compares a quoted test count unless the page pins a release', () => {
  assert.equal(promisedPasses(page), '12');
  assert.equal(promisedPasses(`clone of the [v0.19.0 source](x). ${page}`), undefined);
});

test('reads labels and the entities they name', () => {
  assert.deepEqual(labels(page), ['Service', 'Shop', 'Owner’s claim']);
  assert.equal(normalize('Owner’s\n claim'), "owner's claim");
  const entities = { 'service:shop': {}, 'application:argocd.shop': {}, 'team:b': { title: 'Shop' }, 'team:c': {} };
  assert.deepEqual(mentioned(page, entities), ['service:shop', 'application:argocd.shop', 'team:b']);
});
