//! Write a Seikika surface: another product's API, served behind `/x/<name>/` by its own program
//! (D01M96X8TGAM7WXTFXRARRX1PCQ, docs/design/surfaces.md).
//!
//! `seikika serve` starts the program with four variables, waits for one ready line on stdout,
//! and forwards each authenticated request to it. This crate does the program's half:
//!
//! | Variable | What it is |
//! |---|---|
//! | `SEIKIKA_SURFACE_PROTOCOL` | `v1` |
//! | `SEIKIKA_SURFACE_CONFIG` | The surface's `config` from the manifest, as JSON |
//! | `SEIKIKA_SURFACE_KEY` | A secret core sends with every request, so nothing else is answered |
//! | `SEIKIKA_API_URL` | Where to read `/v1` |
//!
//! A forwarded request carries `Authorization: Bearer tbs_…`, a credential that reads `/v1` as
//! the caller until the response ends, the caller's `user:` id in `seikika-user` and the mount in
//! `x-forwarded-prefix`. [`Caller`] reads them, and [`Surface::get`] reads `/v1` with them:
//!
//! ```no_run
//! use axum::{Json, Router, extract::State, routing::get};
//! use seikika_surface::{Caller, Surface};
//! use std::sync::Arc;
//!
//! async fn me(State(s): State<Arc<Surface>>, caller: Caller) -> Json<serde_json::Value> {
//!     Json(s.get(&caller, "/v1/me").await.unwrap_or_default())
//! }
//!
//! #[tokio::main]
//! async fn main() -> std::io::Result<()> {
//!     let surface = Arc::new(Surface::from_env().map_err(std::io::Error::other)?);
//!     let app = Router::new().route("/me", get(me)).with_state(surface.clone());
//!     surface.serve(app).await
//! }
//! ```

use axum::extract::{FromRequestParts, Request};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

/// The surface protocol this crate speaks.
pub const PROTOCOL: &str = "v1";

/// A surface program's view of the server that runs it.
pub struct Surface {
    api: String,
    key: String,
    config: Value,
    http: reqwest::Client,
}

/// A `/v1` read that did not answer with JSON: its HTTP status (0 when unreachable), and the
/// problem document core sent, if any.
#[derive(Debug, Clone)]
pub struct CoreError {
    pub status: u16,
    pub problem: Value,
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.problem["detail"].as_str() {
            Some(detail) => write!(f, "Seikika answered HTTP {}: {detail}", self.status),
            None if self.status == 0 => write!(f, "Seikika could not be reached"),
            None => write!(f, "Seikika answered HTTP {}", self.status),
        }
    }
}

impl std::error::Error for CoreError {}

impl Surface {
    /// Read the variables `seikika serve` sets. An error names the variable, never a value.
    pub fn from_env() -> Result<Self, String> {
        let var = |name: &str| std::env::var(name).map_err(|_| format!("{name} is not set"));
        let protocol = var("SEIKIKA_SURFACE_PROTOCOL")?;
        if protocol != PROTOCOL {
            return Err(format!(
                "SEIKIKA_SURFACE_PROTOCOL is {protocol}; this surface speaks {PROTOCOL}"
            ));
        }
        let config = match std::env::var("SEIKIKA_SURFACE_CONFIG") {
            Ok(text) if !text.trim().is_empty() => serde_json::from_str(&text)
                .map_err(|_| "SEIKIKA_SURFACE_CONFIG is not JSON".to_owned())?,
            _ => Value::Null,
        };
        Self::new(
            &var("SEIKIKA_API_URL")?,
            &var("SEIKIKA_SURFACE_KEY")?,
            config,
        )
    }

    /// A surface for an explicit server address, key and config: what [`Surface::from_env`]
    /// builds, and what a test builds directly.
    pub fn new(api: &str, key: &str, config: Value) -> Result<Self, String> {
        if key.len() < 32 {
            return Err("the surface key is too short".into());
        }
        let http = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|_| "could not initialize HTTP client")?;
        Ok(Surface {
            api: api.trim_end_matches('/').to_owned(),
            key: key.to_owned(),
            config,
            http,
        })
    }

    /// The surface's `config` from the manifest (`null` when it has none).
    pub fn config(&self) -> &Value {
        &self.config
    }

    /// Listen on a free loopback port, say so on stdout, and serve `app` to requests that carry
    /// this surface's key; any other request gets 403.
    pub async fn serve(&self, app: axum::Router) -> std::io::Result<()> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let listen = listener.local_addr()?;
        let key = Arc::new(self.key.clone());
        let app = app.layer(axum::middleware::from_fn(
            move |req: Request, next: Next| {
                let key = key.clone();
                async move {
                    if keyed(req.headers(), &key) {
                        next.run(req).await
                    } else {
                        (StatusCode::FORBIDDEN, "not from seikika serve").into_response()
                    }
                }
            },
        ));
        println!(
            "{}",
            json!({"type": "ready", "protocol": PROTOCOL, "listen": listen.to_string()})
        );
        axum::serve(listener, app).await
    }

    /// `GET` a `/v1` path (with its query) as the caller.
    pub async fn get(&self, caller: &Caller, path: &str) -> Result<Value, CoreError> {
        self.send(caller, self.http.get(self.url(path))).await
    }

    /// `POST` JSON to a `/v1` path as the caller: the one write a surface credential may make is
    /// `/v1/entities/{id}/refresh`.
    pub async fn post(
        &self,
        caller: &Caller,
        path: &str,
        body: &Value,
    ) -> Result<Value, CoreError> {
        self.send(caller, self.http.post(self.url(path)).json(body))
            .await
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.api)
    }

    async fn send(
        &self,
        caller: &Caller,
        request: reqwest::RequestBuilder,
    ) -> Result<Value, CoreError> {
        let answer = request
            .bearer_auth(&caller.token)
            .header("accept", "application/json")
            .send()
            .await
            .map_err(|_| CoreError {
                status: 0,
                problem: Value::Null,
            })?;
        let status = answer.status().as_u16();
        let body: Value = answer.json().await.unwrap_or(Value::Null);
        if (200..300).contains(&status) {
            Ok(body)
        } else {
            Err(CoreError {
                status,
                problem: body,
            })
        }
    }
}

/// Whether a request carries the surface's key; compared in constant time.
fn keyed(headers: &HeaderMap, key: &str) -> bool {
    let Some(given) = headers
        .get("seikika-surface-key")
        .and_then(|v| v.to_str().ok())
    else {
        return false;
    };
    given.len() == key.len()
        && given
            .bytes()
            .zip(key.bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

/// Who a forwarded request is from, and the credential that reads `/v1` as them.
#[derive(Clone)]
pub struct Caller {
    /// The caller's `user:` id.
    pub user: String,
    /// What the caller's token is limited to, such as `read`, or `None` when it has no limit. A
    /// surface that keeps data of its own should refuse to change it for a caller that only reads.
    pub scope: Option<String>,
    /// Where core mounts this surface, such as `/x/backstage`.
    pub prefix: String,
    token: String,
}

impl std::fmt::Debug for Caller {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Caller")
            .field("user", &self.user)
            .field("scope", &self.scope)
            .field("prefix", &self.prefix)
            .finish_non_exhaustive()
    }
}

impl Caller {
    /// The caller of a request `seikika serve` forwarded, or `None` when a header is missing.
    pub fn from_headers(headers: &HeaderMap) -> Option<Caller> {
        // UTF-8, not only ASCII: a user id can name a person in any script.
        let text = |name: &str| {
            headers
                .get(name)
                .and_then(|v| std::str::from_utf8(v.as_bytes()).ok())
        };
        Some(Caller {
            token: text("authorization")?
                .strip_prefix("Bearer ")
                .filter(|t| t.starts_with("tbs_"))?
                .to_owned(),
            user: text("seikika-user")?.to_owned(),
            scope: text("seikika-scope").map(str::to_owned),
            prefix: text("x-forwarded-prefix").unwrap_or("").to_owned(),
        })
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Caller {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        Caller::from_headers(&parts.headers).ok_or_else(|| {
            (
                StatusCode::UNAUTHORIZED,
                "no caller: requests reach a surface through seikika serve",
            )
                .into_response()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.insert(*k, v.parse().unwrap());
        }
        h
    }

    #[test]
    fn only_the_key_opens_the_surface() {
        let key = "k".repeat(64);
        assert!(keyed(&headers(&[("seikika-surface-key", &key)]), &key));
        assert!(!keyed(
            &headers(&[("seikika-surface-key", &"k".repeat(63))]),
            &key
        ));
        assert!(!keyed(
            &headers(&[("seikika-surface-key", &"j".repeat(64))]),
            &key
        ));
        assert!(!keyed(&headers(&[]), &key));
    }

    #[test]
    fn a_caller_needs_a_surface_credential_and_a_user() {
        let ok = Caller::from_headers(&headers(&[
            ("authorization", "Bearer tbs_abc"),
            ("seikika-user", "user:ada"),
            ("x-forwarded-prefix", "/x/backstage"),
        ]))
        .unwrap();
        assert_eq!(
            (ok.user.as_str(), ok.prefix.as_str()),
            ("user:ada", "/x/backstage")
        );
        assert!(!format!("{ok:?}").contains("tbs_abc"));
        assert!(
            Caller::from_headers(&headers(&[
                ("authorization", "Bearer tbx_personal"),
                ("seikika-user", "user:ada")
            ]))
            .is_none()
        );
        assert!(Caller::from_headers(&headers(&[("authorization", "Bearer tbs_abc")])).is_none());
        // Core forwards a user id as UTF-8, as `HeaderValue::from_str` keeps it.
        let mut h = headers(&[("authorization", "Bearer tbs_abc")]);
        h.insert(
            "seikika-user",
            axum::http::HeaderValue::from_str("user:zoë").unwrap(),
        );
        assert_eq!(Caller::from_headers(&h).unwrap().user, "user:zoë");
    }

    #[test]
    fn a_short_key_is_refused() {
        assert!(Surface::new("http://127.0.0.1:1", "short", Value::Null).is_err());
    }
}
