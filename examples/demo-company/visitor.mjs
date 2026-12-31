// Lets anyone browse the demo as one made-up developer, without signing in. It stands in front of
// the portal, adds that developer's token to each request, and passes on only what reads: a demo
// that strangers can write to would show their texts to everybody else.
const reads = new Set(['GET', 'HEAD']);
const preview = /^\/v1\/actions\/[^/]+\/previews$/;
// The portal's pages read through this one. It has queries and no mutations.
const query = '/v1/graphql';
const submit = /^\/v1\/actions\/[^/]+\/runs$/;
const closed = /^\/(metrics|mcp|auth|v1\/ops|v1\/views\/ops|v1\/connectors)(\/|$)/;
const company = /^https:\/\/[a-z]+\.acme\.example\//;

const bar = `<aside class="demo-bar" aria-label="About this demo"><strong>Demo.</strong> The portal is
real. Acme, its people and its builds are made up. You are Ada, a developer in the Payments team.
Nothing you do is saved. <a href="https://seikika.com/start/">Get Seikika</a> or see
<a href="https://scorecards.seikika.com/">the portal that Seikika's own team uses</a>.</aside>`;
const css = `.demo-bar{padding:.5rem 1.5rem;background:#fff3cd;color:#3d2f00;font:14px/1.4 system-ui,sans-serif}
.demo-bar a{color:inherit}
.demo-outside{max-width:36rem;margin:15vh auto;padding:0 1.5rem;font:16px/1.5 system-ui,sans-serif;overflow-wrap:anywhere}`;
// Acme's other tools do not exist, so their links lead to a page that says so.
const js = `for (const kind of ['click', 'auxclick']) document.addEventListener(kind, (event) => {
  const link = event.target.closest?.('a[href]');
  if (!link || !${company}.test(link.href)) return;
  event.preventDefault();
  window.open('/outside?to=' + encodeURIComponent(link.href), '_blank', 'noopener');
}, true);`;

const text = (body, type) => new Response(body, { headers: { 'content-type': `${type}; charset=utf-8`, 'cache-control': 'max-age=300' } });
const escaped = (value) => value.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);

const refused = (detail) => Response.json({ code: 'demo-only-reads', title: 'Not in this demo', status: 403, detail }, { status: 403 });

function outside(to) {
  if (!company.test(to)) return new Response('Not found', { status: 404 });
  return text(`<!DOCTYPE html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>Outside the demo</title><link rel="stylesheet" href="/demo.css"><main class="demo-outside">
<h1>This page is outside the demo</h1><p>In your own portal this link opens another tool, such as GitHub or Grafana.
Acme is made up, so <code>${escaped(to)}</code> does not exist.</p><p>Close this tab to go back.</p></main></html>`, 'text/html');
}

/** Answer a visitor's request. `portal` sends a request to the portal and `token` is Ada's. */
export async function visit(request, { portal, token }) {
  const url = new URL(request.url);
  if (url.pathname === '/demo.css') return text(css, 'text/css');
  if (url.pathname === '/demo.js') return text(js, 'text/javascript');
  if (url.pathname === '/outside') return outside(url.searchParams.get('to') ?? '');
  const allowed = reads.has(request.method) || (request.method === 'POST' && (url.pathname === query || preview.test(url.pathname)));
  if (request.method === 'POST' && submit.test(url.pathname)) {
    return refused('The demo stops here. In your own portal, this request now goes to the Platform team for approval.');
  }
  if (!allowed || closed.test(url.pathname)) {
    return refused('This demo is for looking around, so it saves nothing.');
  }
  // Only what a read needs: a visitor cannot choose who they are.
  const headers = new Headers({ authorization: `Bearer ${token}` });
  for (const name of ['accept', 'content-type', 'if-none-match']) {
    if (request.headers.has(name)) headers.set(name, request.headers.get(name));
  }
  const body = request.method === 'POST' ? await request.text() : undefined;
  const response = await portal(new Request(url, { method: request.method, headers, body }));
  if (!response.headers.get('content-type')?.startsWith('text/html')) return response;
  const page = (await response.text())
    .replace('</head>', '<link rel="stylesheet" href="/demo.css"><script src="/demo.js" defer></script></head>')
    .replace(/<body[^>]*>/, (tag) => tag + bar);
  const kept = new Headers(response.headers);
  for (const name of ['content-length', 'etag']) kept.delete(name);
  return new Response(page, { status: response.status, headers: kept });
}
