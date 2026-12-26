import assert from 'node:assert/strict';
import test from 'node:test';
import { createProcessor } from '../src/lib/markdown.mjs';

const page = 'Run "this":\n\n<p><code>seikika install --frozen ./...</code></p>\n\n- <code>-- --all</code>\n';

test('a command in an HTML code element keeps its characters', async () => {
  const processor = createProcessor();
  const markdown = await processor.createRenderer({});
  const html = (await markdown.render(page)).code;
  const mdx = await processor.createMdxRenderer({}, {});
  const js = (await mdx.process(page, '/page.mdx', {})).code;
  for (const rendered of [html, js]) {
    assert.match(rendered, /seikika install --frozen \.\/\.\.\./);
    assert.match(rendered, /-- --all/);
    assert.match(rendered, /“this”/);
  }
});

test('each configuration gets its own processor', () => {
  const [first, second] = [createProcessor(), createProcessor()];
  first.options.hastPlugins.push({});
  assert.equal(second.options.hastPlugins.length, 0);
});
