// A practice GitHub on this machine: the `acme` organization with its teams and the service
// template in `template/`, tagged v1.0.0. It keeps everything in memory and needs no account.
// Emulate (https://github.com/vercel-labs/emulate) supplies the API; install it first with
//   npm --prefix scripts/github-emulate ci --ignore-scripts
import { createServer } from 'node:http';
import { readdir, readFile, stat } from 'node:fs/promises';
import { join, relative, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

export const token = 'practice-token';
const emulate = new URL('../../scripts/github-emulate/node_modules/emulate/dist/api.js', import.meta.url).href;
const org = 'acme';
const root = fileURLToPath(new URL('template', import.meta.url));
const version = 'v1.0.0';

/** Emulate 0.15.0 has no organization repository listing, which the connector's full read uses.
 * Answer that one path from the search, and pass every other request through. */
async function withOrganizationListing(github, port) {
  const proxy = createServer(async (request, response) => {
    try {
      const { pathname, search } = new URL(request.url, github.url);
      const listing = request.method === 'GET' && pathname === `/orgs/${org}/repos`;
      const page = search.replace('?', '&');
      const target = listing ? `/search/repositories?q=org:${org}${page}` : pathname + search;
      const chunks = await Array.fromAsync(request);
      const upstream = await fetch(github.url + target, {
        method: request.method,
        headers: {
          authorization: request.headers.authorization ?? '',
          'content-type': request.headers['content-type'] ?? 'application/json',
        },
        body: chunks.length ? Buffer.concat(chunks) : undefined,
      });
      let body = await upstream.text();
      if (listing && upstream.ok) {
        body = JSON.stringify(JSON.parse(body).items);
      }
      response.writeHead(upstream.status, { 'content-type': 'application/json' });
      response.end([204, 304].includes(upstream.status) ? undefined : body);
    } catch (error) {
      console.error('practice GitHub:', error);
      response.writeHead(502, { 'content-type': 'application/json' });
      response.end(JSON.stringify({ message: 'the practice GitHub failed; see its terminal' }));
    }
  });
  await new Promise((resolve, reject) => {
    proxy.once('error', reject);
    proxy.listen(port, '127.0.0.1', resolve);
  });
  return proxy;
}

/** Start the practice GitHub with the files of `directory` in `acme/<repository>`, tagged v1.0.0.
 * Resolves to its `url`, an `api` helper and `close`. */
export async function start(port = 0, { repository = 'service-template', directory = root } = {}) {
  const { createEmulator } = await import(emulate);
  const github = await createEmulator({
    service: 'github',
    hostname: '127.0.0.1',
    port: 0,
    seed: {
      tokens: { [token]: { login: 'maintainer', scopes: ['repo', 'admin:org'] } },
      github: {
        users: [{ login: 'maintainer' }],
        orgs: [{ login: org, members: [{ login: 'maintainer', role: 'admin' }] }],
        repos: [{ owner: org, name: repository, private: true, default_branch: 'main' }],
      },
    },
  });
  const proxy = await withOrganizationListing(github, port);
  const url = `http://127.0.0.1:${proxy.address().port}`;

  async function api(path, method = 'GET', body) {
    const response = await fetch(url + path, {
      method,
      headers: { authorization: `Bearer ${token}`, 'content-type': 'application/json' },
      body: body && JSON.stringify(body),
      signal: AbortSignal.timeout(5_000),
    });
    const text = await response.text();
    if (!response.ok) throw new Error(`${method} ${path}: HTTP ${response.status} ${text}`);
    return text ? JSON.parse(text) : undefined;
  }

  /** Commit the files over the template's main branch and move `tag` to the commit. */
  async function publish(files, tag) {
    const git = `/repos/${org}/${repository}/git`;
    const head = (await api(`${git}/ref/heads/main`)).object.sha;
    const tree = await api(`${git}/trees`, 'POST', { tree: files });
    const commit = await api(`${git}/commits`, 'POST', { message: tag, tree: tree.sha, parents: [head] });
    await api(`${git}/refs/heads/main`, 'PATCH', { sha: commit.sha });
    await api(`${git}/refs`, 'POST', { ref: `refs/tags/${tag}`, sha: commit.sha });
    return commit.sha;
  }

  for (const name of ['checkout', 'platform']) await api(`/orgs/${org}/teams`, 'POST', { name });
  const entries = await readdir(directory, { recursive: true, withFileTypes: true });
  const files = await Promise.all(entries.filter((e) => e.isFile()).map(async (entry) => {
    const file = join(entry.parentPath, entry.name);
    const path = relative(directory, file).split(sep).join('/');
    const executable = (await stat(file)).mode & 0o100;
    return { path, mode: executable ? '100755' : '100644', type: 'blob', content: await readFile(file, 'utf8') };
  }));
  const commit = await publish(files, version);
  return {
    url, api, publish, files, commit,
    async close() {
      proxy.closeAllConnections();
      await new Promise((resolve) => proxy.close(resolve));
      await github.close();
    },
  };
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const github = await start(Number(process.env.PORT ?? 4010));
  console.log(`practice GitHub: ${github.url} (Ctrl+C stops it and forgets everything)`);
}
