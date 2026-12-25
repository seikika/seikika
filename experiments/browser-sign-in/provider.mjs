// An OpenID provider (oidc-provider, certified by the OpenID Foundation) whose accounts are the
// logins of examples/reference-portal, and a page on its site that attacks the portal.
import { createServer } from "node:http";
import { Provider } from "oidc-provider";

const [port, portal] = process.argv.slice(2);
const issuer = `http://127.0.0.1:${port}`;
const provider = new Provider(issuer, {
  clients: [{
    client_id: "portal",
    client_secret: "experiment-only",
    redirect_uris: [`${portal}/auth/callback`],
  }],
  claims: { openid: ["sub"], email: ["email", "email_verified"] },
  findAccount: (_, sub) => ({
    accountId: sub,
    claims: () => ({ sub, email: `${sub}@acme.example`, email_verified: sub !== "bob" }),
  }),
});
const attacks = `<!doctype html><title>Another site</title>
<a href="${portal}/e/repository:payments-api">A link in a chat message</a>
<form method="post" action="${portal}/auth/logout"><button>Forged sign-out</button></form>`;
createServer((req, res) => {
  if (req.url === "/another-site") return res.setHeader("content-type", "text/html").end(attacks);
  return provider.callback()(req, res);
}).listen(Number(port), "127.0.0.1", () => console.log("provider ready"));
