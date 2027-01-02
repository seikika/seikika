# seikika-surface

A Backstage frontend or Port client can read a Seikika portal through the API it already speaks. A **surface** is a separate program that serves that API behind `/x/<name>/` on `seikika serve`. Use this library to connect your program to the portal. [Surface design](../../docs/design/surfaces.md) ([serving other APIs](../../docs/decisions/D01M96X8TGAM7WXTFXRARRX1PCQ.md)).

`seikika serve` starts each surface the manifest declares, waits for its ready line, and forwards
each request it has authenticated. This crate does the rest:

| Item | What it does |
| --- | --- |
| `Surface::from_env` | Reads `SEIKIKA_SURFACE_PROTOCOL`, `SEIKIKA_SURFACE_CONFIG`, `SEIKIKA_SURFACE_KEY` and `SEIKIKA_API_URL` |
| `Surface::serve` | Listens on a free loopback port, prints `{"type":"ready","protocol":"v1","listen":"127.0.0.1:<port>"}`, and refuses (403) any request without the surface's key |
| `Caller` | An axum extractor for who the request is from: the caller's `user:` id and the mount prefix; a request without a surface credential is refused (401) |
| `Surface::get`, `Surface::post` | Read `/v1` as the caller, with the credential core minted for this request |

The credential reads `/v1` and asks for a refresh, nothing else, and core revokes it when the
response ends. A surface keeps no credential of its own, so it sees what its caller may see.

```rust
use axum::{Json, Router, extract::State, routing::get};
use seikika_surface::{Caller, Surface};
use std::sync::Arc;

async fn me(State(s): State<Arc<Surface>>, caller: Caller) -> Json<serde_json::Value> {
    Json(s.get(&caller, "/v1/me").await.unwrap_or_default())
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let surface = Arc::new(Surface::from_env().map_err(std::io::Error::other)?);
    let app = Router::new().route("/me", get(me)).with_state(surface.clone());
    surface.serve(app).await
}
```

The protocol is plain HTTP and stdout, so a surface can be written in any language without this
crate. `seikika-surface-echo`, built here, is the smallest surface; `tests/proxy.rs` runs it
behind `seikika serve` and checks what crosses the boundary. The first product surface is
[seikika-surface-backstage](../seikika-surface-backstage/README.md).

- [Declare a surface in a portal](https://seikika.com/operators/surfaces/)
- [Source and tests](https://github.com/seikika/seikika/tree/main/crates/seikika-surface/src)
