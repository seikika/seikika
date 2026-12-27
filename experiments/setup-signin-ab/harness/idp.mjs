// A small OpenID Connect provider for one test machine. idp.mjs PORT USERS.json
import http from "node:http"; import crypto from "node:crypto"; import fs from "node:fs";
const [port, file] = process.argv.slice(2); const iss = `http://127.0.0.1:${port}`;
const users = JSON.parse(fs.readFileSync(file)); // email -> {password,name}
const { privateKey, publicKey } = crypto.generateKeyPairSync("rsa", { modulusLength: 2048 });
const jwk = { ...publicKey.export({ format: "jwk" }), kid: "k1", alg: "RS256", use: "sig" };
const b64 = (x) => Buffer.from(typeof x === "string" ? x : JSON.stringify(x)).toString("base64url");
const sign = (p) => { const d = `${b64({ alg: "RS256", kid: "k1", typ: "JWT" })}.${b64(p)}`; return `${d}.${crypto.sign("sha256", Buffer.from(d), privateKey).toString("base64url")}`; };
const codes = new Map(), tokens = new Map(); const CLIENT = "portal", SECRET = "portal-secret";
const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
const claims = (email) => ({ sub: b64(email), email, email_verified: true, name: users[email].name, preferred_username: email.split("@")[0] });
const body = async (r) => { let s = ""; for await (const c of r) s += c; return new URLSearchParams(s); };
http.createServer(async (req, res) => {
  const u = new URL(req.url, iss); const json = (c, o) => { res.writeHead(c, { "content-type": "application/json" }); res.end(JSON.stringify(o)); };
  console.log(new Date().toISOString(), req.method, u.pathname);
  if (u.pathname === "/.well-known/openid-configuration") return json(200, { issuer: iss, authorization_endpoint: `${iss}/authorize`, token_endpoint: `${iss}/token`, userinfo_endpoint: `${iss}/userinfo`, jwks_uri: `${iss}/jwks`, response_types_supported: ["code"], subject_types_supported: ["public"], id_token_signing_alg_values_supported: ["RS256"], scopes_supported: ["openid", "email", "profile", "offline_access"], token_endpoint_auth_methods_supported: ["client_secret_basic", "client_secret_post"], code_challenge_methods_supported: ["S256"], claims_supported: ["sub", "email", "email_verified", "name", "preferred_username"], grant_types_supported: ["authorization_code", "refresh_token"] });
  if (u.pathname === "/jwks") return json(200, { keys: [jwk] });
  if (u.pathname === "/authorize") {
    const q = req.method === "POST" ? await body(req) : u.searchParams; const redir = q.get("redirect_uri") ?? "";
    if (q.get("client_id") !== CLIENT || !redir.startsWith("http://127.0.0.1:8080/")) { res.writeHead(400); return res.end("unknown client_id, or redirect_uri outside http://127.0.0.1:8080/"); }
    const user = users[(q.get("username") ?? "").toLowerCase()];
    if (req.method === "POST" && user && user.password === q.get("password")) {
      const code = crypto.randomBytes(16).toString("hex"); codes.set(code, { email: q.get("username").toLowerCase(), nonce: q.get("nonce"), redir, cc: q.get("code_challenge") });
      const to = new URL(redir); to.searchParams.set("code", code); if (q.get("state")) to.searchParams.set("state", q.get("state")); to.searchParams.set("iss", iss);
      res.writeHead(302, { location: to.href }); return res.end();
    }
    const hidden = [...q].filter(([k]) => !["username", "password"].includes(k)).map(([k, v]) => `<input type=hidden name="${esc(k)}" value="${esc(v)}">`).join("");
    res.writeHead(200, { "content-type": "text/html" }); return res.end(`<!doctype html><title>Acme ID</title><h1>Acme ID</h1><form method=post action=/authorize>${hidden}<label>Email <input name=username></label><label>Password <input type=password name=password></label><button id=idp-login>Log in</button></form>`);
  }
  if (u.pathname === "/token") {
    const q = await body(req); let [id, sec] = [q.get("client_id"), q.get("client_secret")]; const a = req.headers.authorization;
    if (a?.startsWith("Basic ")) [id, sec] = Buffer.from(a.slice(6), "base64").toString().split(":").map(decodeURIComponent);
    if (id !== CLIENT || sec !== SECRET) return json(401, { error: "invalid_client" });
    let g; if (q.get("grant_type") === "refresh_token") g = tokens.get(q.get("refresh_token")); else { g = codes.get(q.get("code")); codes.delete(q.get("code")); if (g && (g.redir !== q.get("redirect_uri") || (g.cc && crypto.createHash("sha256").update(q.get("code_verifier") ?? "").digest("base64url") !== g.cc))) g = null; }
    if (!g) return json(400, { error: "invalid_grant" });
    const at = crypto.randomBytes(16).toString("hex"), rt = crypto.randomBytes(16).toString("hex"); tokens.set(at, g); tokens.set(rt, g); const now = Math.floor(Date.now() / 1000);
    return json(200, { access_token: at, refresh_token: rt, token_type: "Bearer", expires_in: 3600, scope: "openid email profile", id_token: sign({ iss, aud: CLIENT, iat: now, exp: now + 3600, ...(g.nonce ? { nonce: g.nonce } : {}), ...claims(g.email) }) });
  }
  if (u.pathname === "/userinfo") { const g = tokens.get((req.headers.authorization ?? "").slice(7)); return g ? json(200, claims(g.email)) : json(401, { error: "invalid_token" }); }
  json(404, { error: "not_found" });
}).listen(Number(port), "127.0.0.1");
