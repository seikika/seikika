import { DurableObject } from "cloudflare:workers";

const host = "http://sql.internal";
const paths = new Set([
  "/v1/checks",
  "/v1/entities?limit=200",
  "/v1/scorecards/github-app-hygiene",
]);

function unavailable() {
  return new Response(null, {status: 503, headers: {"Cache-Control": "no-store"}});
}

// Only the edge sees the bearer. Never proxy caller headers, a request body,
// arbitrary SQL, or a caller-supplied destination to the container.
export default {
  async fetch(request, env) {
    if (!["all", "reader"].includes(env.SCOPE)) return unavailable();
    const secret = env.SQL_STAGE_TOKEN;
    if (!/^[0-9a-f]{64}$/.test(secret ?? "")) return unavailable();
    const auth = request.headers.get("authorization") ?? "";
    const encoder = new TextEncoder();
    if (!/^Bearer [0-9a-f]{64}$/.test(auth) ||
        !crypto.subtle.timingSafeEqual(encoder.encode(auth), encoder.encode("Bearer " + secret))) {
      return new Response(null, {status: 401, headers: {
        "WWW-Authenticate": "Bearer", "Cache-Control": "no-store",
      }});
    }
    const url = new URL(request.url);
    const route = url.pathname + url.search;
    if (request.method !== "GET" || !paths.has(route)) {
      return new Response(null, {status: 404, headers: {"Cache-Control": "no-store"}});
    }
    try {
      const response = await env.SQL_STAGE.getByName("staging").fetch(host + route);
      if (!response.ok) {
        await response.body?.cancel();
        return unavailable();
      }
      return new Response(response.body, {headers: {
        "Content-Type": "application/json", "Cache-Control": "private, no-store",
      }});
    } catch {
      return unavailable();
    }
  },
};

export class SqlStaging extends DurableObject {
  #starting;

  async #start(container) {
    // A warm instance can survive a Worker deployment. Never reuse the old
    // image or an instance started with a different visibility policy.
    if (container.running) {
      const running = await container.inspect();
      if (running?.image === container.images.base && running.labels.scope === this.env.SCOPE) return;
      if (container.running) await container.destroy();
    }
    container.start({
      image: container.images.base, instance: "basic", enableInternet: false,
      env: {SCOPE: this.env.SCOPE}, labels: {scope: this.env.SCOPE},
    });
    await container.setInactivityTimeout(120_000);
    const deadline = Date.now() + 40_000;
    while (Date.now() < deadline) {
      const res = await container.getTcpPort(8080).fetch(host + "/readyz", {
        signal: AbortSignal.timeout(1000),
      }).catch(() => null);
      await res?.body?.cancel();
      if (res?.ok) return;
      await scheduler.wait(250);
    }
    throw new Error("Staging container did not start");
  }

  async fetch(request) {
    const container = this.ctx.container;
    if (!this.#starting) {
      this.#starting = this.#start(container).finally(() => { this.#starting = undefined; });
    }
    await this.#starting;
    await container.setInactivityTimeout(120_000);
    return container.getTcpPort(8080).fetch(request, {signal: AbortSignal.timeout(50_000)});
  }
}
