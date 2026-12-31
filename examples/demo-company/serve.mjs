// Run the demo on this machine: the tools' stand-in, the portal and the visitors' front door.
//   node examples/demo-company/serve.mjs     then open http://127.0.0.1:8080
import { spawn } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { readdir, readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { fileURLToPath } from 'node:url';
import { answer } from './stand-in.mjs';
import { visit } from './visitor.mjs';

const here = (path) => fileURLToPath(new URL(path, import.meta.url));
const port = Number(process.env.PORT ?? 8080);
const portalPort = port + 1;
const toolsPort = port + 2;

const template = here('../create-service/template/');
const entries = await readdir(template, { recursive: true, withFileTypes: true });
const files = await Promise.all(entries.filter((entry) => entry.isFile()).map(async (entry) => {
  const path = `${entry.parentPath}/${entry.name}`.slice(template.length).replace(/^\//, '');
  return { path, content: await readFile(template + path, 'utf8') };
}));
const repositories = await readdir(here('catalog'));

function serve(on, handler, host = '127.0.0.1') {
  return new Promise((resolve) => createServer(async (incoming, outgoing) => {
    try {
      const chunks = await Array.fromAsync(incoming);
      const request = new Request(`http://127.0.0.1:${on}${incoming.url}`, {
        method: incoming.method, headers: incoming.headers, body: chunks.length ? Buffer.concat(chunks) : undefined,
      });
      const response = await handler(request);
      outgoing.writeHead(response.status, Object.fromEntries(response.headers));
      outgoing.end(Buffer.from(await response.arrayBuffer()));
    } catch (error) {
      console.error(error.message);
      outgoing.writeHead(502).end('The portal does not answer yet.');
    }
  }).listen(on, host, resolve));
}

const token = `tbx_${randomBytes(24).toString('hex')}`;
const bin = process.env.SEIKIKA_BIN_DIR ?? here('../../target/debug');
await serve(toolsPort, (request) => answer(request, { files, repositories }));
const portal = spawn(`${bin}/seikika`, ['serve', here('.'), '--listen', `127.0.0.1:${portalPort}`], {
  stdio: 'inherit',
  env: {
    ...process.env, SEIKIKA_CONNECTORS_DIR: bin, SEIKIKA_AUTH_MODE: 'token',
    SEIKIKA_PATS: `ada@acme.example=${token}`, DEMO_CATALOG: here('catalog'),
    GITHUB_API_URL: `http://127.0.0.1:${toolsPort}/github`, PAGERDUTY_API_URL: `http://127.0.0.1:${toolsPort}/pagerduty`,
    SEIKIKA_SECRET_GITHUB_TOKEN: 'stand-in', SEIKIKA_SECRET_PAGERDUTY_TOKEN: 'stand-in',
  },
});
portal.on('exit', (code) => process.exit(code ?? 1));
for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, () => portal.kill(signal));
await serve(port, (request) => visit(request, {
  token,
  portal: async (inner) => {
    const url = new URL(inner.url);
    url.port = portalPort;
    const response = await fetch(new Request(url, inner), { redirect: 'manual' });
    const headers = new Headers(response.headers);
    // fetch has already unpacked the body.
    for (const name of ['content-encoding', 'content-length', 'transfer-encoding']) headers.delete(name);
    return new Response(response.body, { status: response.status, headers });
  },
}), process.env.DEMO_HOST);
console.log(`The demo: http://127.0.0.1:${port}`);
