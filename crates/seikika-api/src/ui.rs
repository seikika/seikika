//! The Astro portal build, embedded so the server can ship in the Rust binary.

use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};

// rustc prints the first missing file's line, so the line itself says what makes it.
const INDEX: &str = include_str!("../ui-dist/index.html"); // Missing? Run `mise run build:ui` (or `pnpm install && pnpm build`)
const DIAGRAM: &str = include_str!("../ui-dist/diagram.html");
include!("../ui-dist/assets.rs");

const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'self'; form-action 'self'; base-uri 'self'; frame-ancestors 'none'";
/// The page that draws diagrams runs in a frame of the portal, without an origin: it can read no
/// session and call no API. Mermaid writes inline styles.
const DIAGRAM_CSP: &str = "default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; img-src data:; frame-ancestors 'self'; sandbox allow-scripts";

pub(crate) fn response(content_type: &str, body: impl IntoResponse) -> Response {
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CONTENT_SECURITY_POLICY, CSP),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        body,
    )
        .into_response()
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(crate) fn entity(title: &str, owner: Option<&str>) -> Response {
    let title = escape_html(title);
    let owner = owner
        .map(|owner| format!("<p>Owner: {}</p>", escape_html(owner)))
        .unwrap_or_default();
    let header = format!("<header id=\"seikika-initial-entity\"><h1>{title}</h1>{owner}</header>");
    let page = INDEX
        .replace(
            "<title>Seikika</title>",
            &format!("<title>{title} · Seikika</title>"),
        )
        .replace("<!-- seikika:entity -->", &header);
    let mut result = response("text/html; charset=utf-8", page);
    result.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("private, no-store"),
    );
    result
}

// Only build-time, fingerprinted scripts and styles use this negotiation. Private HTML and
// viewer-specific JSON retain their own cache and encoding policies.
pub(crate) fn gzip_representation(headers: &HeaderMap) -> Option<bool> {
    let (mut gzip, mut identity, mut wildcard) = (None, None, None);
    for value in headers.get_all(header::ACCEPT_ENCODING) {
        for item in value.to_str().unwrap_or_default().split(',') {
            let (encoding, weight) =
                item.trim()
                    .split_once(';')
                    .map_or((item, 1.0), |(name, param)| {
                        let q = param
                            .trim()
                            .split_once('=')
                            .filter(|(key, _)| key.trim().eq_ignore_ascii_case("q"))
                            .and_then(|(_, val)| val.trim().parse::<f32>().ok())
                            .filter(|v| (0.0..=1.0).contains(v))
                            .unwrap_or(0.0);
                        (name, q)
                    });
            match encoding.trim().to_ascii_lowercase().as_str() {
                "gzip" => gzip = Some(weight),
                "identity" => identity = Some(weight),
                "*" => wildcard = Some(weight),
                _ => {}
            }
        }
    }
    let gzip = gzip.or(wildcard).unwrap_or(0.0);
    let plain = identity.unwrap_or(if wildcard == Some(0.0) { 0.0 } else { 1.0 });
    if gzip > 0.0 && identity.is_none_or(|w| gzip >= w) {
        Some(true)
    } else if plain > 0.0 {
        Some(false)
    } else {
        None
    }
}

/// What a path may end with after an entity ID (`routes.rs`).
const ENTITY_VIEWS: [&str; 6] = [
    "scorecards",
    "view",
    "refresh",
    "graph",
    "explain",
    "workloads",
];

/// Serve the embedded assets and the portal shell for client-side routes.
pub async fn asset(uri: Uri, headers: HeaderMap) -> Response {
    let path = uri.path();
    if let Some((_, ctype, plain, gzip)) = ASSETS.iter().find(|(asset, ..)| *asset == path) {
        let Some(compressed) = gzip_representation(&headers) else {
            return (
                StatusCode::NOT_ACCEPTABLE,
                [(header::VARY, "Accept-Encoding")],
            )
                .into_response();
        };
        let mut res = response(ctype, if compressed { *gzip } else { *plain });
        let h = res.headers_mut();
        h.insert(
            header::VARY,
            header::HeaderValue::from_static("Accept-Encoding"),
        );
        h.insert(
            header::CACHE_CONTROL,
            header::HeaderValue::from_static("public, max-age=31536000, immutable"),
        );
        if compressed {
            h.insert(
                header::CONTENT_ENCODING,
                header::HeaderValue::from_static("gzip"),
            );
        }
        return res;
    }
    if path == "/diagram" {
        let mut page = response("text/html; charset=utf-8", DIAGRAM);
        page.headers_mut().insert(
            header::CONTENT_SECURITY_POLICY,
            header::HeaderValue::from_static(DIAGRAM_CSP),
        );
        return page;
    }
    if path == "/robots.txt" {
        return StatusCode::NOT_FOUND.into_response();
    }
    if is_document(path) || api_version(path) {
        return crate::routes::problem(StatusCode::NOT_FOUND, "not-found", unrouted(path));
    }
    if ["/v1/", "/mcp", "/assets/", "/auth/"]
        .iter()
        .any(|reserved| path.starts_with(reserved))
    {
        return crate::routes::problem(StatusCode::NOT_FOUND, "not-found", unrouted(path));
    }
    shell()
}

/// Whether `path` names a file that a program looks for, such as `/openapi.json`. The page of the
/// portal with status 200 would tell it that the file exists.
fn is_document(path: &str) -> bool {
    let name = path
        .trim_start_matches("/.well-known")
        .trim_start_matches('/');
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    !name.contains('/') && matches!(ending, Some("json" | "yaml" | "yml" | "xml" | "txt"))
}

/// `/v1`, or a version of the API that doesn't exist. A program must not get a page for it.
fn api_version(path: &str) -> bool {
    let first = path.split('/').nth(1).unwrap_or_default();
    first
        .strip_prefix('v')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Why no route answers `path`. An entity ID with a plain slash, as the API itself prints it, looks
/// like a longer path, so say how to write it.
fn unrouted(path: &str) -> String {
    let Some(rest) = path.strip_prefix("/v1/entities/") else {
        return format!("no route {path}");
    };
    // An entity's actions are not a subresource of the entity; they are listed on their own.
    if let Some(id) = rest.strip_suffix("/actions") {
        let id = id.replace('/', "%2F");
        return format!("no route {path}. List an entity's actions at /v1/actions?entity={id}");
    }
    let (id, view) = rest
        .rsplit_once('/')
        .filter(|(_, last)| ENTITY_VIEWS.contains(last))
        .map_or((rest, ""), |(id, last)| (id, last));
    let id = id.replace('/', "%2F");
    if !id.contains("%2F") {
        return format!("no route {path}");
    }
    if view.is_empty() {
        format!("no route {path}. Write each slash in an entity ID as %2F: /v1/entities/{id}")
    } else {
        format!(
            "no route {path}. Write each slash in an entity ID as %2F: /v1/entities/{id}/{view}"
        )
    }
}

/// The portal's page without any catalog data: its scripts load that as the caller.
pub(crate) fn shell() -> Response {
    response("text/html; charset=utf-8", INDEX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_slash_in_an_entity_id_is_explained() {
        for (path, says) in [
            (
                "/v1/entities/component:default/web",
                "/v1/entities/component:default%2Fweb",
            ),
            (
                "/v1/entities/component:default/web/graph",
                "/v1/entities/component:default%2Fweb/graph",
            ),
        ] {
            assert!(unrouted(path).ends_with(says), "{}", unrouted(path));
        }
        assert_eq!(unrouted("/v1/entitys/x"), "no route /v1/entitys/x");
    }

    #[test]
    fn an_entitys_actions_point_to_their_own_listing() {
        // The id's own slashes are encoded, whether the caller wrote them plain or as %2F.
        for path in [
            "/v1/entities/component:default/web/actions",
            "/v1/entities/component:default%2Fweb/actions",
        ] {
            assert!(
                unrouted(path).ends_with(
                    ". List an entity's actions at /v1/actions?entity=component:default%2Fweb"
                ),
                "{}",
                unrouted(path)
            );
        }
        // An id without a slash needs no encoding.
        assert_eq!(
            unrouted("/v1/entities/component:web/actions"),
            "no route /v1/entities/component:web/actions. List an entity's actions at /v1/actions?entity=component:web"
        );
    }

    #[test]
    fn a_file_that_is_not_there_is_told_from_a_page() {
        for path in ["/openapi.json", "/sitemap.xml", "/.well-known/security.txt"] {
            assert!(is_document(path), "{path}");
        }
        for page in ["/", "/catalog/Component", "/e/component:a.json", "/search"] {
            assert!(!is_document(page), "{page}");
        }
    }

    #[test]
    fn static_asset_representation_honors_explicit_exclusions_and_preferences() {
        for (value, expected) in [
            ("", Some(false)),
            ("br, GZip", Some(true)),
            ("br", Some(false)),
            ("gzip;q=0, *;q=1", Some(false)),
            ("identity;q=1, gzip;q=0.2", Some(false)),
            ("gzip;q=0.5, identity;q=0", Some(true)),
            ("*;q=0", None),
            ("*;q=0, gzip", Some(true)),
            ("gzip;q=invalid", Some(false)),
        ] {
            let mut headers = HeaderMap::new();
            headers.insert(header::ACCEPT_ENCODING, value.parse().unwrap());
            assert_eq!(gzip_representation(&headers), expected, "{value}");
        }
    }

    #[tokio::test]
    async fn entity_uses_the_astro_document_and_escapes_text() {
        let response = entity("<Checkout>", Some("Payments & Billing"));
        assert_eq!(
            response.headers()[header::CACHE_CONTROL],
            "private, no-store"
        );
        let body = axum::body::to_bytes(response.into_body(), 16_384)
            .await
            .unwrap();
        let html = std::str::from_utf8(&body).unwrap();
        assert!(html.contains("&lt;Checkout&gt; · Seikika"));
        assert!(html.contains("Owner: Payments &amp; Billing"));
        assert!(ASSETS.iter().any(|(path, content_type, ..)| {
            content_type.starts_with("text/javascript") && html.contains(path)
        }));
        assert!(ASSETS.iter().any(|(path, content_type, ..)| {
            content_type.starts_with("text/css") && html.contains(path)
        }));
    }
}
