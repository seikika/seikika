//! The operator's own components and pages (docs/design/ui-bundles.md): built JavaScript that the
//! portal reads from disk and serves from its own origin, so the published program needs no rebuild.

use crate::state::AppState;
use axum::extract::{Path as Route, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use flate2::Compression;
use flate2::write::GzEncoder;
use seikika_model::Manifest;
use seikika_model::manifest::UiBundle;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// What one bundle may hold. The server keeps it in memory, and a browser has to load it.
const MAX_BYTES: u64 = 32 << 20;
const MAX_FILES: usize = 2_000;

/// What is served, by file name ending. Anything else beside the module, such as its source or a
/// settings file, stays unpublished.
const TYPES: [(&str, &str); 11] = [
    ("js", "text/javascript; charset=utf-8"),
    ("mjs", "text/javascript; charset=utf-8"),
    ("css", "text/css; charset=utf-8"),
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("woff", "font/woff"),
    ("woff2", "font/woff2"),
];

fn content_type(path: &Path) -> Option<&'static str> {
    let ending = path.extension()?.to_str()?;
    TYPES.iter().find(|(e, _)| *e == ending).map(|(_, t)| *t)
}

/// One bundle as read from disk.
pub struct Bundle {
    pub name: String,
    /// The entry module's file name.
    pub entry: String,
    /// What the files hold. It is part of their address, so a browser may keep them forever.
    pub digest: String,
    files: BTreeMap<String, File>,
}

struct File {
    kind: &'static str,
    plain: Vec<u8>,
    /// The same, compressed, where that helps.
    gzip: Option<Vec<u8>>,
}

impl File {
    fn new(kind: &'static str, plain: Vec<u8>) -> Self {
        let text = kind.starts_with("text/") || kind == "image/svg+xml";
        let gzip = text.then(|| {
            let mut out = GzEncoder::new(Vec::new(), Compression::default());
            out.write_all(&plain).and_then(|()| out.finish()).ok()
        });
        Self {
            kind,
            gzip: gzip.flatten(),
            plain,
        }
    }
}

impl Bundle {
    /// Read the directory of the entry module.
    pub fn read(declared: &UiBundle) -> Result<Self, String> {
        if !declared.entry_is_servable() {
            return Err(format!(
                "its entry {:?} is not a .js or .mjs file below its path",
                declared.entry
            ));
        }
        if declared.leaves_its_package() {
            return Err("its package names hidden files or files outside its own directory".into());
        }
        let module = declared.entry_file();
        let dir = module.parent().unwrap_or(Path::new("."));
        let entry = module
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !module.is_file() {
            return Err(format!(
                "{} does not exist. Build it first",
                module.display()
            ));
        }
        if seikika_model::load::resolve(dir).is_ok() {
            return Err(format!(
                "{} holds the portal's own files, and everything beside the entry is published. Move the bundle to a directory of its own",
                dir.display()
            ));
        }
        let mut files = BTreeMap::new();
        let mut bytes = 0;
        for (name, _) in listing(dir)? {
            let path = dir.join(&name);
            let Some(kind) = content_type(&path) else {
                continue;
            };
            let body = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            bytes += body.len() as u64;
            if bytes > MAX_BYTES || files.len() == MAX_FILES {
                return Err(format!(
                    "{} holds more than {} MiB or {MAX_FILES} files",
                    dir.display(),
                    MAX_BYTES >> 20
                ));
            }
            files.insert(name, File::new(kind, body));
        }
        let mut hasher = Sha256::new();
        for (name, file) in &files {
            for part in [name.as_bytes(), &file.plain] {
                hasher.update((part.len() as u64).to_be_bytes());
                hasher.update(part);
            }
        }
        let digest = hasher.finalize().into_iter().take(12);
        Ok(Self {
            name: declared.name.clone(),
            entry,
            digest: digest.map(|b| format!("{b:02x}")).collect(),
            files,
        })
    }

    fn address(&self) -> String {
        format!("/ui/bundles/{}/{}/{}", self.name, self.digest, self.entry)
    }
}

type Seen = Vec<(String, (u64, Option<SystemTime>))>;

/// The files under `dir` with their size and time, without hidden ones, dependencies and links that
/// lead elsewhere.
fn listing(dir: &Path) -> Result<Seen, String> {
    let root = dir
        .canonicalize()
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut out = Vec::new();
    let mut open = vec![String::new()];
    while let Some(at) = open.pop() {
        let here = root.join(&at);
        let entries = std::fs::read_dir(&here).map_err(|e| format!("{}: {e}", here.display()))?;
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if name.starts_with('.') || name == "node_modules" {
                continue;
            }
            let inside = entry
                .path()
                .canonicalize()
                .ok()
                .filter(|p| p.starts_with(&root));
            let Some(meta) = inside.and_then(|p| p.metadata().ok()) else {
                continue;
            };
            let path = if at.is_empty() {
                name
            } else {
                format!("{at}/{name}")
            };
            if meta.is_file() {
                out.push((path, (meta.len(), meta.modified().ok())));
            } else if !entry.file_type().is_ok_and(|t| t.is_symlink()) {
                // A linked directory could lead back up, and never end.
                open.push(path);
            }
            if out.len() + open.len() > MAX_FILES * 4 {
                return Err(format!("{} holds too many files", dir.display()));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// What the last look found: the bundles that could be read, and why others could not.
#[derive(Default)]
struct Loaded {
    seen: Vec<Option<Seen>>,
    bundles: Arc<Vec<Bundle>>,
}

/// The portal's bundles, read when they are first asked for.
#[derive(Default)]
pub struct Bundles(Mutex<Option<Loaded>>);

impl Bundles {
    /// The bundles that could be read. With `watch`, files that changed on disk are read again: an
    /// author reloads the page and sees the change. Without it a server keeps what it started with.
    pub fn get(&self, m: &Manifest, watch: bool) -> Arc<Vec<Bundle>> {
        let declared = m.ui.iter().flat_map(|ui| &ui.bundles);
        let mut held = self.0.lock().unwrap();
        if let Some(loaded) = held.as_ref()
            && !watch
        {
            return loaded.bundles.clone();
        }
        let seen: Vec<Option<Seen>> = declared
            .clone()
            .map(|b| listing(b.entry_file().parent()?).ok())
            .collect();
        if let Some(loaded) = held.as_ref().filter(|loaded| loaded.seen == seen) {
            return loaded.bundles.clone();
        }
        let read = |b: &UiBundle| {
            Bundle::read(b)
                .inspect_err(|e| tracing::warn!(bundle = b.name, "UI bundle left out: {e}"))
                .ok()
        };
        let bundles = Arc::new(declared.filter_map(read).collect::<Vec<_>>());
        *held = Some(Loaded {
            seen,
            bundles: bundles.clone(),
        });
        bundles
    }
}

/// The portal's bundles as this server serves them now.
pub(crate) fn of(state: &AppState) -> Arc<Vec<Bundle>> {
    state.bundles.get(&state.manifest, state.authn.is_dev())
}

/// What the portal's page needs to load them: the modules and the pages for the menu.
pub fn describe(m: &Manifest, bundles: &[Bundle]) -> Option<Value> {
    if bundles.is_empty() {
        return None;
    }
    let modules: Vec<Value> = bundles
        .iter()
        .map(|b| json!({"name": b.name, "module": b.address()}))
        .collect();
    let pages: Vec<Value> = m
        .ui
        .iter()
        .flat_map(|ui| ui.pages().0)
        .filter(|page| bundles.iter().any(|b| b.name == page.bundle))
        .map(|page| json!({"name": page.name, "title": page.title, "component": page.component, "with": page.with.cloned().unwrap_or_default()}))
        .collect();
    Some(json!({"bundles": modules, "pages": pages}))
}

/// `GET /ui/bundles/{name}/{digest}/{file}`, for whoever may open the portal: the operator wrote
/// these files, and what they say about the company is for its own people.
pub(crate) async fn file(
    State(state): State<Arc<AppState>>,
    Route((name, digest, file)): Route<(String, String, String)>,
    headers: HeaderMap,
) -> Response {
    // The browser loads a module without the header that names a development user (`?as=`). Whoever
    // reaches such a server can name any user, so a refusal would keep nothing from them. The server
    // refuses to start this way off the loopback address, unless its operator accepts that.
    if !state.authn.is_dev()
        && let Err(refused) = state.caller(&headers).await
    {
        return refused;
    }
    let bundles = of(&state);
    let found = bundles
        .iter()
        .find(|b| b.name == name && b.digest == digest)
        .and_then(|b| b.files.get(&file));
    let Some(found) = found else {
        return crate::routes::problem(
            StatusCode::NOT_FOUND,
            "not-found",
            format!("no file {file} in this version of the UI bundle {name}. Reload the page"),
        );
    };
    let Some(compressed) = crate::ui::gzip_representation(&headers) else {
        return StatusCode::NOT_ACCEPTABLE.into_response();
    };
    let mut answer = match found.gzip.as_ref().filter(|_| compressed) {
        Some(gzip) => {
            let mut answer = crate::ui::response(found.kind, gzip.clone());
            answer
                .headers_mut()
                .insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
            answer
        }
        None => crate::ui::response(found.kind, found.plain.clone()),
    };
    // The address names what the files hold, so it never answers with anything else.
    let keep = HeaderValue::from_static("private, max-age=31536000, immutable");
    answer.headers_mut().insert(header::CACHE_CONTROL, keep);
    answer
        .headers_mut()
        .insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    answer
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use tower::ServiceExt;

    fn portal(root: &Path) -> Value {
        std::fs::create_dir_all(root.join("ui/img")).unwrap();
        std::fs::create_dir_all(root.join("ui/node_modules/dep")).unwrap();
        for (name, text) in [
            ("ui/costs.js", "export default [];"),
            ("ui/img/logo.svg", "<svg/>"),
            ("ui/.env", "TOKEN=1"),
            ("ui/.hidden.js", "0"),
            ("ui/costs.ts", "typed"),
            ("ui/costs.js.map", "{}"),
            ("ui/node_modules/dep/index.js", "0"),
            ("secret.js", "0"),
        ] {
            std::fs::write(root.join(name), text).unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("secret.js"), root.join("ui/linked.js")).unwrap();
        json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "demo", "owner": "group:operators", "seikika": "0.21"},
            "ui": {"bundles": [{"name": "acme", "path": root.join("ui"), "entry": "costs.js", "mounts": [
                {"slot": "page:costs", "title": "Cloud costs", "component": "acme/costs", "with": {"top": 5}}]}]},
        })
    }

    fn serving(document: &Value, auth_mode: &str) -> Arc<AppState> {
        let manifest = serde_json::from_value(document.clone()).unwrap();
        let store = Arc::new(seikika_store::SharedMem::default());
        let config = crate::Config {
            auth_mode: auth_mode.into(),
            ..Default::default()
        };
        let mode = seikika_authz::authn::Mode::parse(auth_mode).unwrap();
        let authn = seikika_authz::authn::AuthConfig::from_env(mode);
        let authn = seikika_authz::authn::Authenticator::new(authn, None);
        crate::app_state_with(manifest, document, store, None, config, authn, None)
    }

    async fn get(state: &Arc<AppState>, path: &str, headers: &[(&str, &str)]) -> Response {
        let mut request = Request::get(path);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request.body(Body::empty()).unwrap();
        crate::routes::router(state.clone())
            .oneshot(request)
            .await
            .unwrap()
    }

    const ANN: (&str, &str) = ("x-seikika-user", "ann");

    #[tokio::test]
    async fn only_what_a_browser_loads_is_served_and_only_to_a_reader() {
        let dir = tempfile::tempdir().unwrap();
        let document = portal(dir.path());
        let state = serving(&document, "dev");
        let bundles = of(&state);
        let names: Vec<_> = bundles[0].files.keys().map(String::as_str).collect();
        assert_eq!(names, ["costs.js", "img/logo.svg"]);
        let module = bundles[0].address();
        assert_eq!(
            describe(&state.manifest, &bundles),
            Some(json!({
                "bundles": [{"name": "acme", "module": module}],
                "pages": [{"name": "costs", "title": "Cloud costs", "component": "acme/costs", "with": {"top": 5}}],
            }))
        );

        let answer = get(&state, &module, &[ANN]).await;
        assert_eq!(answer.status(), StatusCode::OK);
        let header = |name| answer.headers()[name].to_str().unwrap();
        assert_eq!(header("content-type"), "text/javascript; charset=utf-8");
        assert_eq!(header("x-content-type-options"), "nosniff");
        assert_eq!(
            header("cache-control"),
            "private, max-age=31536000, immutable"
        );
        let text = to_bytes(answer.into_body(), 1 << 20).await.unwrap();
        assert_eq!(&text[..], b"export default [];");
        let packed = get(&state, &module, &[ANN, ("accept-encoding", "gzip")]).await;
        assert_eq!(packed.headers()["content-encoding"], "gzip");

        let beside = |file: &str| module.replace("costs.js", file);
        for hidden in [".env", "costs.ts", "linked.js", "..%2Fsecret.js"] {
            let answer = get(&state, &beside(hidden), &[ANN]).await;
            assert_eq!(answer.status(), StatusCode::NOT_FOUND, "{hidden}");
        }
        let stranger = get(&serving(&document, "token"), &module, &[ANN]).await;
        assert_eq!(stranger.status(), StatusCode::UNAUTHORIZED);
        // As the browser asks for it on a local portal opened with `?as=ann`: without the name.
        let local = get(&state, &module, &[]).await;
        assert_eq!(local.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn a_changed_file_gets_a_new_address_only_while_developing() {
        let dir = tempfile::tempdir().unwrap();
        let document = portal(dir.path());
        for (mode, watched) in [("dev", true), ("token", false)] {
            std::fs::write(dir.path().join("ui/costs.js"), "export default [];").unwrap();
            let state = serving(&document, mode);
            let first = of(&state)[0].address();
            assert_eq!(of(&state)[0].address(), first);
            std::fs::write(dir.path().join("ui/costs.js"), "export default [1];").unwrap();
            assert_eq!(of(&state)[0].address() != first, watched, "{mode}");
        }
    }

    #[test]
    fn a_bundle_without_its_module_or_beside_the_manifest_is_refused_with_the_reason() {
        let dir = tempfile::tempdir().unwrap();
        let document = portal(dir.path());
        let mut bundle: UiBundle =
            serde_json::from_value(document["ui"]["bundles"][0].clone()).unwrap();
        std::fs::write(dir.path().join("ui/seikika.yaml"), "").unwrap();
        let refused = |bundle: &UiBundle| Bundle::read(bundle).err().unwrap();
        assert!(refused(&bundle).contains("portal's own files"));
        bundle.entry = "dist/costs.js".into();
        assert!(refused(&bundle).contains("does not exist. Build it first"));
        // Releases before this one accepted any entry, so only the server refuses these.
        for entry in ["../secret.js", ".hidden.js", "/costs.js", "costs.ts", ""] {
            bundle.entry = entry.into();
            assert!(refused(&bundle).contains("below its path"), "{entry}");
        }
    }

    #[test]
    fn a_page_that_cannot_be_named_drawn_or_told_apart_is_not_in_the_menu() {
        let dir = tempfile::tempdir().unwrap();
        let mut document = portal(dir.path());
        document["ui"]["bundles"][0]["mounts"] = json!([
            {"slot": "page:untitled", "component": "acme/costs"},
            {"slot": "page:undrawn", "title": "Undrawn"},
            {"slot": "page:costs", "title": "Costs", "component": "acme/costs"},
            {"slot": "page:costs", "title": "Costs again", "component": "acme/costs"},
            {"slot": "action:deploy"},
        ]);
        let manifest: Manifest = serde_json::from_value(document).unwrap();
        let bundle = Bundle::read(&manifest.ui.as_ref().unwrap().bundles[0]).unwrap();
        let shown = describe(&manifest, &[bundle]).unwrap();
        assert_eq!(
            shown["pages"],
            json!([{"name": "costs", "title": "Costs", "component": "acme/costs", "with": {}}])
        );
    }
}
