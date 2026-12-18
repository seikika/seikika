// Inspect the deployed shape of the site, including links after Next rebases them.
// Run at the checkout root. With no flag this is the blog portal's NDJSON producer.
import assert from 'node:assert/strict';
import { promisify } from 'node:util';
import { execFile, execFileSync } from 'node:child_process';
import { globSync, readFileSync, statSync } from 'node:fs';
import { resolve, sep } from 'node:path';
import { launchChromium } from './chromium.mjs';

const dist = resolve('npm/site/dist');
const origin = 'https://seikika.com';
const posts = globSync('**/*.{md,mdx}', { cwd: 'npm/site/src/content/docs/blog' })
  .filter(file => file !== 'index.mdx').map(file => file.replace(/\.mdx?$/, ''));
assert(posts.length, 'Expected at least one article');
const editions = ['', '/next'];
const route = (base, slug) => `${base}/blog/${slug}/`;

function target(url) {
  const path = resolve(dist, '.' + decodeURIComponent(url.pathname));
  if (!path.startsWith(dist + sep) && path !== dist) return;
  const file = url.pathname.endsWith('/') ? resolve(path, 'index.html') : path;
  return statSync(file, { throwIfNoEntry: false })?.isFile() ? file : undefined;
}

// Only contact reviewed public origins. Never follow an article's redirect into the CI network.
// A rate limit or outage cannot tell us a source was removed. Leave those for editorial review.
const requests = new Map();
async function external(url) {
  if (url.protocol !== 'https:' || url.username || url.password) return false;
  if (!['https://claude.dev', 'https://github.com'].includes(url.origin)) return true;
  url.hash = '';
  if (!requests.has(url.href)) {
    const args = ['-q', '--globoff', '-sS', '-o', '/dev/null', '--max-time', '8', '-w', '%{http_code}', url.href];
    requests.set(url.href, promisify(execFile)('curl', args).then(({ stdout }) => stdout,
      error => { if (error.code === 'ENOENT') throw error; return 'unavailable'; }));
  }
  const status = await requests.get(url.href);
  if (['404', '410'].includes(status)) return false;
  if (!status.startsWith('2')) console.warn('Verify citation manually:', status, url.href);
  return true;
}

async function resolves(page, href) {
  const url = new URL(href);
  if (url.origin !== origin) return external(url);
  const file = target(url);
  if (!file) return false;
  if (!url.hash) return true;
  return page.evaluate(([html, id]) => !!new DOMParser().parseFromString(html, 'text/html')
    .getElementById(id), [readFileSync(file, 'utf8'), decodeURIComponent(url.hash.slice(1))]);
}

async function collect(page, base) {
  const index = base + '/blog/';
  await page.goto(origin + base + '/');
  await page.locator(`header nav a[href="${index}"]`).click();
  await page.waitForURL(origin + index);
  const summaries = await page.locator('[data-blog-index] article').evaluateAll(items => items.map(item => ({
    href: item.querySelector('a').getAttribute('href'),
    purpose: item.querySelector('[data-purpose]').innerText.trim(),
    credit: item.querySelector('[data-role]').innerText,
    published: item.querySelector('time').dateTime,
  })));
  assert.deepEqual(summaries.map(s => s.href).sort(), posts.map(slug => route(base, slug)).sort());
  const dates = summaries.map(s => s.published);
  assert.deepEqual(dates, [...dates].sort().reverse(), 'Newest post first');
  for (const slug of posts) {
    const summary = summaries.find(s => s.href === route(base, slug));
    await page.goto(origin + summary.href);
    const article = page.locator('[data-blog-post]');
    assert.equal(await article.locator('[data-role]').innerText(), summary.credit);
    assert.equal(await article.locator('time').getAttribute('datetime'), summary.published);
    assert.equal(await article.locator('a').first().getAttribute('href'), index);
    assert(await article.isVisible(), 'Article should be visible on a phone');
    assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), summary.href);
    const facts = await article.evaluate(post => {
      const body = post.querySelector('[data-post-body]');
      const text = selector => post.querySelector(selector)?.innerText.trim() ?? '';
      return {
        role: post.querySelector('[data-role]').dataset.role,
        author: text('[data-role] strong'),
        contribution: text('[data-contribution]'),
        audience: text('[data-audience]').replace(/^For /, ''),
        words: body.innerText.match(/\S+/g)?.length ?? 0,
        examples: body.querySelectorAll('pre code, table tbody tr').length,
        links: [...body.querySelectorAll('a[href]')].map(a => a.href),
      };
    });
    const { links, ...fields } = facts;
    const unique = [...new Set(links)];
    const results = await Promise.all(unique.map(href => resolves(page, href)));
    const broken = unique.filter((_, i) => !results[i]);
    const sources = links.filter(href => new URL(href).origin !== origin);
    const data = { ...fields, slug: base + '/blog/' + slug, purpose: summary.purpose,
      broken, citations: sources.length };
    console.log(JSON.stringify({ type: 'record', kind: 'article', externalId: 'article:' + data.slug, data }));
  }
}

async function measure() {
  const browser = await launchChromium();
  try {
    const page = await browser.newPage({ javaScriptEnabled: false, viewport: { width: 390, height: 844 } });
    page.setDefaultTimeout(15000);
    await page.route('**/*', request => {
      const url = new URL(request.request().url());
      const file = url.origin === origin && target(url);
      return file ? request.fulfill({ path: file }) : request.abort();
    });
    for (const base of editions) await collect(page, base);
  } finally {
    await browser.close();
  }
}

function check() {
  const result = execFileSync('seikika', ['report', '.seikika/blog', '-o', 'json'], { encoding: 'utf8' });
  const scores = JSON.parse(result).scores['blog-publication'];
  assert.deepEqual(Object.keys(scores).sort(), editions.flatMap(base =>
    posts.map(slug => 'post:' + base + '/blog/' + slug)).sort(), 'Missing article measurements');
  for (const [id, score] of Object.entries(scores)) {
    assert.equal(score.level, 'checked', id + ' ' + JSON.stringify(score));
    assert(Object.values(score.rules).every(status => status === 'pass'), JSON.stringify(score));
    console.log('Passed publication checks for', id);
  }
}

if (process.argv.includes('--check')) check();
else await measure();
