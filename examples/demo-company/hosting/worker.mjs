// Serves the demo container on Cloudflare. It holds no secrets and no data, so a restart starts
// it afresh. After half an hour without visitors it sleeps, and the next visitor wakes it.
import { DurableObject } from 'cloudflare:workers';
import { wake } from './wake.mjs';

export class Demo extends DurableObject {
  #ready;

  async fetch(request) {
    const { container } = this.ctx;
    const port = container.getTcpPort(8080);
    const inside = (path, init) => port.fetch(new Request(new URL(path, 'http://demo'), init));
    if (!container.running) {
      this.#ready = undefined;
      // The demo reads nothing outside its container, so it gets no network.
      container.start({ enableInternet: false });
    }
    this.#ready ??= container.setInactivityTimeout(30 * 60_000).then(() => wake(() => inside('/readyz')))
      .catch((error) => { console.error('The demo did not start', error); return false; });
    if (!await this.#ready) {
      this.#ready = undefined;
      return waking(request);
    }
    const { pathname, search } = new URL(request.url);
    return inside(pathname + search, request);
  }
}

function waking(request) {
  const headers = { 'cache-control': 'no-store', 'retry-after': '3' };
  if (!request.headers.get('accept')?.includes('text/html')) return new Response('The demo is starting', { status: 503, headers });
  return new Response(`<!DOCTYPE html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<meta http-equiv="refresh" content="3"><title>The demo is starting</title><main style="max-width:36rem;margin:15vh auto;padding:0 1.5rem;font:16px/1.5 system-ui,sans-serif">
<h1>The demo is starting</h1><p>It sleeps when nobody visits. This page opens it as soon as it is ready.</p></main></html>`,
  { status: 503, headers: { ...headers, 'content-type': 'text/html; charset=utf-8' } });
}

export default {
  fetch: (request, env) => env.DEMO.getByName('demo').fetch(request),
};
