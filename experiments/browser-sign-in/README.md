# Browser sign-in rehearsal

Runs [browser sign-in](../../docs/design/browser-sign-in.md) the way a person meets it: Chromium, an
independent OpenID provider ([oidc-provider](https://github.com/panva/node-oidc-provider), MIT, which
the OpenID Foundation lists as certified), TLS in front of two portal replicas, one Postgres and
OpenFGA. It checks what the Rust tests cannot: what a real browser does with the cookies, the
redirects and another site's requests.

```sh
cargo build -p seikika-cli
SEIKIKA_OPENFGA_BIN=/path/to/openfga experiments/browser-sign-in/run.sh
```

It needs PostgreSQL 16, Node with Playwright and Chromium, and openssl. Pass a directory to keep the
screenshots. Each check prints `ok` or `MISS`, and a miss exits 1. CI runs it as
`mise run acceptance:sign-in`.

| File | What it is |
|---|---|
| [run.sh](run.sh) | Starts everything on free ports, runs the checks, and searches the servers' logs for a secret or a code |
| [provider.mjs](provider.mjs) | The provider, with its development sign-in page |
| [front.mjs](front.mjs) | TLS, sending requests to the replicas in turn |
| [browser.mjs](browser.mjs) | What the browser does, and what it must refuse to do |

The provider accepts any password. Do not copy its settings.
