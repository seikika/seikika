import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { appendFile, mkdtemp, readFile, rm } from "node:fs/promises";
import { createServer, request } from "node:http";
import { pipeline } from "node:stream";
import { createGzip, gzipSync } from "node:zlib";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { createFixture } from "../fixture.mjs";

export const viewer = "dave";
export const id = "repository:payments-api";
export const listen = (server) =>
  new Promise((ok, fail) => server.once("error", fail).listen(0, "127.0.0.1", ok));
export const close = (server) => new Promise((ok) => server.close(ok));

export function routeUrls(origin, exportUrl) {
  return {
    entity: origin + "/e/" + encodeURIComponent(id) + "?as=" + viewer,
    search: origin + "/report?as=" + viewer + "#search?q=repo",
    offline: exportUrl + "#entity/" + encodeURIComponent(id),
  };
}

// Both the API and Lighthouse suites exercise the same signed-in live routes and exported document.
export async function withCatalogFixture(binary, count, run) {
  assert(Number.isSafeInteger(count) && count >= 0);
  assert(process.env.SEIKIKA_OPENFGA_BIN, "Set SEIKIKA_OPENFGA_BIN to your local fixture executable");
  const dir = await mkdtemp(join(tmpdir(), "catalog-loading-"));
  let portal, site;
  try {
    const fixture = await createFixture(dir);
    const messages = Array.from({ length: count }, (_, i) =>
      JSON.stringify({
        type: "record",
        kind: "repository",
        externalId: "github:repo/" + (10000 + i),
        data: {
          id: 10000 + i,
          name: "bench-repo-" + i,
          archived: false,
          default_branch_protected: true,
          admins: [viewer],
        },
      }),
    );
    await appendFile(join(fixture, "fixtures/github.ndjson"), "\n" + messages.join("\n") + "\n");
    const env = { ...process.env, SEIKIKA_STATE_DIR: join(dir, "state"), SEIKIKA_AUTH_MODE: "dev" };
    const file = join(dir, "report.html");
    execFileSync(binary, ["report", fixture, "--fixtures", "-o", "html", "--out", file], { env });
    const html = await readFile(file);
    const compressed = gzipSync(html);
    site = createServer((req, res) => {
      if (req.url === "/hosted.html" && /\bgzip\b/.test(req.headers["accept-encoding"] ?? "")) {
        return res
          .writeHead(200, {
            "content-type": "text/html",
            "cache-control": "no-store",
            vary: "Accept-Encoding",
            "content-encoding": "gzip",
          })
          .end(compressed);
      }
      if (req.url !== "/report.html" && req.url !== "/hosted.html") return res.writeHead(404).end();
      res.writeHead(200, { "content-type": "text/html", "cache-control": "no-store" }).end(html);
    });
    await listen(site);
    const portProbe = createServer();
    await listen(portProbe);
    const address = portProbe.address();
    await close(portProbe);
    const origin = "http://127.0.0.1:" + address.port;
    portal = spawn(binary, ["serve", fixture, "--fixtures", "--listen", "127.0.0.1:" + address.port], {
      env,
      stdio: "ignore",
    });
    let ready = false;
    for (let i = 0; i < 600 && portal.exitCode === null; i++) {
      if (
        await fetch(origin + "/readyz")
          .then((r) => r.ok)
          .catch(() => false)
      ) {
        ready = true;
        break;
      }
      await delay(100);
    }
    assert(ready, "fixture portal did not start");
    return await run(origin, "http://127.0.0.1:" + site.address().port + "/report.html");
  } finally {
    if (portal && portal.exitCode === null && portal.signalCode === null) {
      const stopped = once(portal, "exit");
      portal.kill();
      await stopped;
    }
    if (site?.listening) await close(site);
    await rm(dir, { recursive: true, force: true });
  }
}

// Paired experiment. Both arms forward GETs to the real fixture CLI on loopback.
export function reportProxy(origin, mode) {
  return createServer((req, res) => {
    if (req.method !== "GET" || !req.url.startsWith("/") || req.url.startsWith("//"))
      return res.writeHead(400).end();
    const upstream = request(origin + req.url, { headers: req.headers }, (incoming) => {
      const headers = { ...incoming.headers };
      const compress =
        mode === "gzip-report" &&
        req.url.split("?")[0] === "/v1/views/report" &&
        incoming.statusCode === 200 &&
        /\bgzip\b/.test(req.headers["accept-encoding"] ?? "") &&
        !headers["content-encoding"];
      if (compress) {
        delete headers["content-length"];
        headers["content-encoding"] = "gzip";
        headers.vary = "Accept-Encoding";
      }
      res.writeHead(incoming.statusCode, headers);
      if (compress) pipeline(incoming, createGzip(), res, () => {});
      else pipeline(incoming, res, () => {});
    });
    upstream.on("error", () => res.destroy());
    res.on("close", () => upstream.destroy());
    upstream.end();
  });
}
