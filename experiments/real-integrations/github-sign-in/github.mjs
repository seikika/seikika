// github.com and api.github.com on this machine, for programs that use this file's HTTPS proxy.
// Emulate supplies the accounts, the sign-in page and the API. This front adds what Emulate 0.15.0
// leaves out and GitHub documents: PKCE, and an API that refuses a request without a User-Agent.
//   node github.mjs WORK PORTAL_ORIGIN     WORK holds key.pem and cert.pem for both names
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { createServer as createTls } from 'node:https';
import { connect } from 'node:net';
import { createEmulator } from '../../../scripts/github-emulate/node_modules/emulate/dist/api.js';

const [work, portal] = process.argv.slice(2);
const emulate = await createEmulator({
  service: 'github', hostname: '127.0.0.1', port: 0,
  seed: {
    tokens: { seed: { login: 'alice-gh', scopes: ['repo'] } },
    github: {
      users: [{ login: 'alice-gh' }, { login: 'stranger' }],
      oauth_apps: [{
        client_id: 'Iv1.portal', client_secret: 'experiment-only', name: 'Portal',
        redirect_uris: [`${portal}/auth/callback`],
      }],
    },
  },
});
const requests = [];
const challenges = [];
const json = (response, status, body) => {
  response.writeHead(status, { 'content-type': 'application/json' });
  response.end(JSON.stringify(body));
};
const tls = createTls({ key: readFileSync(`${work}/key.pem`), cert: readFileSync(`${work}/cert.pem`) }, async (request, response) => {
  const body = Buffer.concat(await Array.fromAsync(request));
  const { host } = request.headers;
  const url = new URL(request.url, `https://${host}`);
  const form = new URLSearchParams(String(body));
  requests.push({ method: request.method, host, path: url.pathname, query: Object.fromEntries(url.searchParams),
    form: Object.keys(Object.fromEntries(form)), accept: request.headers.accept, agent: request.headers['user-agent'] });
  writeFileSync(`${work}/requests.json`, JSON.stringify(requests, null, 1));
  if (host === 'api.github.com' && !request.headers['user-agent']) return json(response, 403, { message: 'Request forbidden by administrative rules.' });
  if (url.pathname === '/login/oauth/authorize') challenges.push(url.searchParams.get('code_challenge'));
  if (url.pathname === '/login/oauth/access_token' && challenges.some(Boolean)) {
    const sent = createHash('sha256').update(form.get('code_verifier') ?? '').digest('base64url');
    // https://docs.github.com/en/apps/oauth-apps/maintaining-oauth-apps/troubleshooting-oauth-app-access-token-request-errors
    if (!challenges.includes(sent)) return json(response, 200, { error: 'bad_verification_code' });
  }
  const answer = await fetch(emulate.url + request.url, {
    method: request.method, redirect: 'manual', body: body.length ? body : undefined,
    headers: Object.fromEntries(['authorization', 'content-type', 'accept', 'cookie'].flatMap((name) => (
      request.headers[name] ? [[name, request.headers[name]]] : []))),
  });
  const headers = Object.fromEntries([...answer.headers].filter(([name]) => !['content-length', 'content-encoding', 'transfer-encoding'].includes(name)));
  response.writeHead(answer.status, headers);
  response.end(Buffer.from(await answer.arrayBuffer()));
});
await new Promise((ready) => tls.listen(0, '127.0.0.1', ready));
const proxy = createServer((_, response) => response.writeHead(405).end());
proxy.on('connect', (request, socket, head) => {
  if (!['github.com:443', 'api.github.com:443'].includes(request.url)) return socket.end('HTTP/1.1 403 Forbidden\r\n\r\n');
  const to = connect(tls.address().port, '127.0.0.1', () => {
    socket.write('HTTP/1.1 200 OK\r\n\r\n');
    to.write(head);
    to.pipe(socket).pipe(to);
  });
  for (const end of [to, socket]) end.on('error', () => { to.destroy(); socket.destroy(); });
});
await new Promise((ready) => proxy.listen(0, '127.0.0.1', ready));
const alice = await (await fetch(`${emulate.url}/users/alice-gh`)).json();
console.log(JSON.stringify({ proxy: `http://127.0.0.1:${proxy.address().port}`, id: alice.id, node: alice.node_id }));
