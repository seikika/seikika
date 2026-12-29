import { initialRead, predecessor } from "./reliability.mjs";
import { DurableObject } from "cloudflare:workers";

const PORT = 8080;
const IDLE_TIMEOUT_MS = 30 * 60 * 1000;
const STARTUP_TIMEOUT_MS = 25_000;
const GITHUB_APP_BINDINGS = ["GITHUB_APP_ID", "SEIKIKA_SECRET_GITHUB_APP_PRIVATE_KEY"];

function telemetryEnvironment(env) {
  const { SEIKIKA_OTLP_ENDPOINT, SEIKIKA_OTLP_TOKEN } = env;
  if (!SEIKIKA_OTLP_ENDPOINT && !SEIKIKA_OTLP_TOKEN) return {};
  if (!/^https:\/\/[a-z0-9.-]+\/?$/i.test(SEIKIKA_OTLP_ENDPOINT ?? "") ||
      !/^[a-f0-9]{64}$/.test(SEIKIKA_OTLP_TOKEN ?? "")) {
    console.error("OTLP disabled: set an HTTPS SEIKIKA_OTLP_ENDPOINT and a hex SEIKIKA_OTLP_TOKEN");
    return {};
  }
  return {
    SEIKIKA_TELEMETRY: "prod",
    RUST_LOG: "info",
    OTEL_SERVICE_NAME: "seikika-demo",
    OTEL_EXPORTER_OTLP_ENDPOINT: SEIKIKA_OTLP_ENDPOINT,
    OTEL_EXPORTER_OTLP_PROTOCOL: "http/protobuf",
    OTEL_EXPORTER_OTLP_HEADERS: `authorization=Bearer%20${SEIKIKA_OTLP_TOKEN}`,
    OTEL_TRACES_SAMPLER: "always_on",
    OTEL_METRIC_EXPORT_INTERVAL: "15000",
  };
}

function containerEnvironment(env) {
  const { DATABASE_URL, SEIKIKA_SIGNING_KEY, SEIKIKA_AUTH_MODE } = env;
  if (!DATABASE_URL || !/^[0-9a-f]{64}$/i.test(SEIKIKA_SIGNING_KEY ?? "")) {
    throw new Error("Set DATABASE_URL and a 32-byte hex SEIKIKA_SIGNING_KEY");
  }
  const { SEIKIKA_PREVIEW_ACCESS_ISSUER, SEIKIKA_PREVIEW_ACCESS_AUDIENCE, SEIKIKA_PREVIEW_ACCESS_ADMIN } = env;
  const publicCatalog = env.SEIKIKA_PUBLIC_REPOSITORIES
    ? { SEIKIKA_PUBLIC_REPOSITORIES: env.SEIKIKA_PUBLIC_REPOSITORIES }
    : {};
  // The build approves each policy change, so a new one must not take over by itself.
  const predecessor = {
    SEIKIKA_POLICY_CHANGES: "approved",
    ...(env.SEIKIKA_REPLACES_POLICY && { SEIKIKA_REPLACES_POLICY: env.SEIKIKA_REPLACES_POLICY }),
  };
  const organization = Object.fromEntries(
    GITHUB_APP_BINDINGS.filter(name => env[name]).map(name => [name, env[name]]),
  );
  if (SEIKIKA_PREVIEW_ACCESS_ISSUER || SEIKIKA_PREVIEW_ACCESS_AUDIENCE || SEIKIKA_PREVIEW_ACCESS_ADMIN) {
    if (!SEIKIKA_PREVIEW_ACCESS_ISSUER || !SEIKIKA_PREVIEW_ACCESS_AUDIENCE || !SEIKIKA_PREVIEW_ACCESS_ADMIN) {
      throw new Error("Set all three managed Preview Access bindings");
    }
    return {
      ...organization,
      ...publicCatalog,
      ...predecessor,
      DATABASE_URL,
      SEIKIKA_SIGNING_KEY,
      SEIKIKA_AUTH_MODE: "cloudflare-access",
      SEIKIKA_CF_TEAM_DOMAIN: SEIKIKA_PREVIEW_ACCESS_ISSUER,
      SEIKIKA_AUDIENCE: SEIKIKA_PREVIEW_ACCESS_AUDIENCE,
      SEIKIKA_SEED_ADMIN: SEIKIKA_PREVIEW_ACCESS_ADMIN,
    };
  }
  const catalog = env.SEIKIKA_CLOUDFLARE_CATALOG_TOKEN
    ? { SEIKIKA_CLOUDFLARE_CATALOG_TOKEN: env.SEIKIKA_CLOUDFLARE_CATALOG_TOKEN }
    : {};
  const values = { ...organization, ...catalog, ...predecessor, DATABASE_URL, SEIKIKA_SIGNING_KEY, SEIKIKA_AUTH_MODE };
  if (SEIKIKA_AUTH_MODE === "cloudflare-access") {
    const { SEIKIKA_CF_TEAM_DOMAIN, SEIKIKA_AUDIENCE } = env;
    if (!SEIKIKA_CF_TEAM_DOMAIN || !SEIKIKA_AUDIENCE) {
      throw new Error("Set SEIKIKA_CF_TEAM_DOMAIN and SEIKIKA_AUDIENCE for Cloudflare Access");
    }
    return { ...values, ...publicCatalog, SEIKIKA_CF_TEAM_DOMAIN, SEIKIKA_AUDIENCE };
  }
  if (SEIKIKA_AUTH_MODE !== "token") {
    throw new Error("SEIKIKA_AUTH_MODE must be token or cloudflare-access");
  }
  return values;
}

export class SeikikaContainer extends DurableObject {
  #starting;
  #listening = false;

  async #start(container) {
    if (!container.running) {
      const env = { ...containerEnvironment(this.env), ...telemetryEnvironment(this.env) };
      if (this.env.SEIKIKA_POLICY_TRANSFER) {
        if (env.SEIKIKA_REPLACES_POLICY) throw Error("Remove the manual policy predecessor first");
        Object.assign(env, await predecessor(this.env.SEIKIKA_POLICY_TRANSFER, this.ctx.storage, Date.now()));
      }
      container.start({ env, enableInternet: true });
    }
    await container.setInactivityTimeout(IDLE_TIMEOUT_MS);
    const port = container.getTcpPort(PORT);
    const deadline = Date.now() + STARTUP_TIMEOUT_MS;
    while (Date.now() < deadline) {
      // Wait for the HTTP listener. The portal's /readyz still reports whether federation is ready.
      const response = await port.fetch("http://seikika/healthz", {
        signal: AbortSignal.timeout(1_000),
      }).catch(() => null);
      if (response) {
        await response.body?.cancel();
        if (response.ok) {
          this.#listening = true;
          return;
        }
      }
      await scheduler.wait(250);
    }
    throw new Error("Seikika HTTP startup timed out");
  }

  async fetch(request) {
    const container = this.ctx.container;
    if (!container.running || !this.#listening) {
      this.#listening = false;
      this.#starting ??= this.#start(container).finally(() => {
        this.#starting = undefined;
      });
      try {
        await this.#starting;
      } catch (error) {
        console.error(
          "Seikika container did not start serving HTTP",
          error instanceof Error ? error.name : "Unknown error",
        );
        return new Response("Seikika is unavailable", {
          status: 503,
          headers: { "Retry-After": "5" },
        });
      }
    }

    const url = new URL(request.url);
    url.protocol = "http:";
    url.host = "seikika";
    url.port = "";
    const forwarded = new Request(url, request);
    forwarded.headers.delete("Host");
    const port = container.getTcpPort(PORT);
    const response = await initialRead(forwarded, req => port.fetch(req), ms => scheduler.wait(ms));
    if (response.status === 502 && response.headers.get("content-type")?.includes("json")) {
      const problem = await response.clone().json().catch(() => null);
      if (problem?.code === "authz-unavailable") {
        console.error("Seikika authorization unavailable");
      }
    }
    return response;
  }
}

export default {
  fetch(request, env) {
    const { pathname } = new URL(request.url);
    if (pathname === "/metrics" || pathname === "/metrics/") {
      return new Response("Not found", { status: 404 });
    }
    return env.SEIKIKA.getByName("primary").fetch(request);
  },
};
