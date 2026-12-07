//! The `git-files` connector (in-image, stdio): one `catalog-info` record per repository file.
//! `SEIKIKA_CONNECTOR_CONFIG`: `{"org", "paths": ["catalog-info.yaml"], "root"?: "/dir"}` reads
//! `<root>/<repo>/<path>` from a local checkout; without `root` it lists the org's repositories
//! and reads files through the GitHub contents API (`token`, `apiUrl` as for `github`).
//! Record: `git:<org>/<repo>/<path>` → `{repo, path, content}` (content parsed from YAML).
//!
//! `splitKinds: true` emits one record per Backstage document (`component`, `api`, `system`,
//! `domain`, `resource`) so a multi-document `catalog-info.yaml` becomes one entity per kind.
//! `files` (for example `["README.md"]`) emits `file` records `{repo, path, present: true}`.
//! The external id of a split document is `git:<org>/<repo>/<path>#<kind>:<name>`.
//!
//! A refresh reads only inside the checkout or the org's repositories: it answers `not_found`
//! for an id whose repository or path has an empty, `.` or `..` segment or a `\`, `%`, `?` or
//! `#`, or whose path is not in `paths` (in `files`, for a `file` record).

use seikika_connect::sdk::{Out, Source, run_stdio};
use serde_json::{Value, json};
use std::path::PathBuf;

struct GitFiles {
    org: String,
    paths: Vec<String>,
    files: Vec<String>,
    split: bool,
    root: Option<PathBuf>,
    api: String,
    token: Option<String>,
    http: reqwest::Client,
}

fn ext(org: &str, repo: &str, path: &str) -> String {
    format!("git:{org}/{repo}/{path}")
}

/// YAML documents in a catalog file. A leading `---` and a line that is exactly `---` separate
/// documents, which is how Backstage writes several entities in one `catalog-info.yaml`.
fn yaml_documents(text: &str) -> Vec<Value> {
    let mut out = Vec::new();
    for part in text.split("\n---") {
        let doc = part.trim().trim_start_matches("---").trim();
        if doc.is_empty() {
            continue;
        }
        if let Ok(value) = serde_norway::from_str::<Value>(doc)
            && value.is_object()
        {
            out.push(value);
        }
    }
    out
}

/// The connector record kind for one Backstage entity, when it is one of the five catalog kinds.
fn catalog_kind(doc: &Value) -> Option<String> {
    let kind = doc.get("kind")?.as_str()?.to_ascii_lowercase();
    let name = doc.pointer("/metadata/name")?.as_str()?;
    if name.is_empty() {
        return None;
    }
    match kind.as_str() {
        "component" | "api" | "system" | "domain" | "resource" => Some(kind),
        _ => None,
    }
}

impl GitFiles {
    fn from_env() -> Result<Self, String> {
        let cfg: Value = serde_json::from_str(
            &std::env::var("SEIKIKA_CONNECTOR_CONFIG").unwrap_or_else(|_| "{}".into()),
        )
        .map_err(|e| format!("SEIKIKA_CONNECTOR_CONFIG: {e}"))?;
        let s = |k: &str| cfg.get(k).and_then(Value::as_str).map(str::to_owned);
        let list = |k: &str| -> Option<Vec<String>> {
            cfg[k].as_array().map(|a| {
                a.iter()
                    .filter_map(|p| p.as_str().map(str::to_owned))
                    .collect()
            })
        };
        Ok(GitFiles {
            org: s("org").ok_or("config needs `org`")?,
            paths: list("paths").unwrap_or_else(|| vec!["catalog-info.yaml".into()]),
            files: list("files").unwrap_or_default(),
            split: cfg
                .get("splitKinds")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            root: s("root").map(PathBuf::from),
            api: s("apiUrl")
                .or_else(|| std::env::var("GITHUB_API_URL").ok())
                .unwrap_or_else(|| "https://api.github.com".into()),
            token: s("token").or_else(|| std::env::var("GITHUB_TOKEN").ok()),
            http: reqwest::Client::new(),
        })
    }

    fn kinds(&self) -> Vec<String> {
        if !self.split {
            return vec!["catalog-info".into()];
        }
        let mut kinds = vec![
            "component".into(),
            "api".into(),
            "system".into(),
            "domain".into(),
            "resource".into(),
        ];
        if !self.files.is_empty() {
            kinds.push("file".into());
        }
        kinds
    }

    async fn get(&self, path: &str) -> Result<Option<Value>, String> {
        let mut req = self
            .http
            .get(format!("{}{path}", self.api))
            .header("user-agent", "seikika-connector-git-files")
            .header("accept", "application/vnd.github+json");
        if let Some(t) = &self.token {
            req = req.bearer_auth(t);
        }
        let r = req.send().await.map_err(|e| e.to_string())?;
        match r.status().as_u16() {
            404 => Ok(None),
            s if (200..300).contains(&s) => r.json().await.map(Some).map_err(|e| e.to_string()),
            s => Err(format!("GET {path}: HTTP {s}")),
        }
    }

    async fn repos(&self) -> Result<Vec<String>, String> {
        if let Some(root) = &self.root {
            let mut v: Vec<String> = std::fs::read_dir(root)
                .map_err(|e| format!("{}: {e}", root.display()))?
                .flatten()
                .filter(|e| e.path().is_dir())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            v.sort();
            return Ok(v);
        }
        let mut out = Vec::new();
        for page in 1..=1000 {
            let Some(list) = self
                .get(&format!(
                    "/orgs/{}/repos?per_page=100&page={page}",
                    self.org
                ))
                .await?
            else {
                break;
            };
            let items = list.as_array().cloned().unwrap_or_default();
            out.extend(
                items
                    .iter()
                    .filter_map(|r| r["name"].as_str().map(str::to_owned)),
            );
            if items.len() < 100 {
                break;
            }
        }
        Ok(out)
    }

    async fn read(&self, repo: &str, path: &str) -> Result<Option<String>, String> {
        if let Some(root) = &self.root {
            return Ok(std::fs::read_to_string(root.join(repo).join(path)).ok());
        }
        Ok(self
            .get(&format!("/repos/{}/{repo}/contents/{path}", self.org))
            .await?
            .and_then(|f| f["content"].as_str().map(decode_base64)))
    }

    async fn emit(&self, repo: &str, path: &str, out: &mut Out) -> Result<bool, String> {
        let Some(text) = self.read(repo, path).await? else {
            return Ok(false);
        };
        match serde_norway::from_str::<Value>(&text) {
            Ok(content) => out.record(
                "catalog-info",
                &ext(&self.org, repo, path),
                json!({"repo": repo, "path": path, "content": content}),
            ),
            Err(e) => out.log("warn", &format!("{repo}/{path}: not valid YAML: {e}")),
        }
        Ok(true)
    }

    async fn emit_docs(
        &self,
        repo: &str,
        path: &str,
        kinds: &[String],
        out: &mut Out,
    ) -> Result<(), String> {
        let Some(text) = self.read(repo, path).await? else {
            return Ok(());
        };
        for doc in yaml_documents(&text) {
            let Some(kind) = catalog_kind(&doc) else {
                continue;
            };
            if !kinds.iter().any(|k| k == &kind) {
                continue;
            }
            out.record(
                &kind,
                &self.doc_id(repo, path, &kind, &doc),
                json!({"repo": repo, "path": path, "content": doc}),
            );
        }
        Ok(())
    }

    async fn emit_file(&self, repo: &str, path: &str, out: &mut Out) -> Result<bool, String> {
        if self.read(repo, path).await?.is_none() {
            return Ok(false);
        }
        out.record(
            "file",
            &ext(&self.org, repo, path),
            json!({"repo": repo, "path": path, "present": true}),
        );
        Ok(true)
    }

    /// The external id of one split document: `git:<org>/<repo>/<path>#<kind>:<name>`.
    fn doc_id(&self, repo: &str, path: &str, kind: &str, doc: &Value) -> String {
        let name = doc["metadata"]["name"].as_str().unwrap_or_default();
        format!("git:{}/{repo}/{path}#{kind}:{name}", self.org)
    }

    fn file_path(id_path: &str) -> &str {
        id_path.split('#').next().unwrap_or(id_path)
    }

    /// The repository and file a refresh id of `kind` names, or `None` when the id is not one
    /// this connector may read, so that every refresh branch answers such an id `not_found`.
    ///
    /// Ids may carry run inputs (an action's `refresh.ids`), so the repository and path are
    /// checked before they reach the file system or the contents API. Each must be plain `/`
    /// segments, none of them empty, `.` or `..`, with no `\`, `%`, `?` or `#`; this keeps the
    /// read inside `<root>/<repo>` and inside `/repos/<org>/<repo>/contents/`. The path must also
    /// be one this connector reads: a `files` entry for a `file` record, a `paths` entry otherwise.
    fn refresh_target<'a>(&self, kind: &str, id: &'a str) -> Option<(&'a str, &'a str)> {
        let (repo, raw) = id
            .strip_prefix(&format!("git:{}/", self.org))?
            .split_once('/')?;
        let path = Self::file_path(raw);
        let read = if self.split && kind == "file" {
            &self.files
        } else {
            &self.paths
        };
        (plain_segments(repo) && plain_segments(path) && read.iter().any(|p| p == path))
            .then_some((repo, path))
    }

    async fn refresh_one(&self, kind: &str, id: &str, out: &mut Out) -> Result<bool, String> {
        let Some((repo, path)) = self.refresh_target(kind, id) else {
            return Ok(false);
        };
        // A scoped refresh re-reads exactly the ids it names (connector-control §4), so only the
        // requested record is emitted, never its siblings in the same file.
        if self.split && kind == "file" {
            return Ok(id == ext(&self.org, repo, path) && self.emit_file(repo, path, out).await?);
        }
        if self.split {
            let Some(text) = self.read(repo, path).await? else {
                return Ok(false);
            };
            // Resync emits every document in order, so a repeated name ends with the last one.
            let found = yaml_documents(&text).into_iter().rev().find(|doc| {
                catalog_kind(doc).as_deref() == Some(kind)
                    && id == self.doc_id(repo, path, kind, doc)
            });
            let Some(doc) = found else {
                return Ok(false);
            };
            out.record(
                kind,
                id,
                json!({"repo": repo, "path": path, "content": doc}),
            );
            return Ok(true);
        }
        if kind == "catalog-info" && id == ext(&self.org, repo, path) {
            return self.emit(repo, path, out).await;
        }
        Ok(false)
    }
}

/// Whether `s` is one or more `/`-separated segments that stay where they are joined: no empty,
/// `.` or `..` segment (so no leading `/`), no `\` (a separator on Windows) and none of `%`, `?`
/// and `#`, which a URL would decode or cut.
fn plain_segments(s: &str) -> bool {
    !s.contains(['\\', '%', '?', '#']) && s.split('/').all(|seg| !matches!(seg, "" | "." | ".."))
}

fn decode_base64(s: &str) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut out, mut buf, mut bits) = (Vec::new(), 0u32, 0u32);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        let Some(v) = T.iter().position(|&t| t == c) else {
            continue;
        };
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl Source for GitFiles {
    fn name(&self) -> &str {
        "git-files"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn capabilities(&self) -> Value {
        if !self.split {
            return json!({"refresh": {"catalog-info": ["external_ids"]}, "resync": ["catalog-info"], "max_concurrency": 1});
        }
        let kinds = self.kinds();
        let mut refresh = serde_json::Map::new();
        for kind in &kinds {
            refresh.insert(kind.clone(), json!(["external_ids"]));
        }
        json!({"refresh": refresh, "resync": kinds, "max_concurrency": 1})
    }

    async fn handle(&mut self, cmd: &Value, out: &mut Out) -> Result<(), String> {
        match cmd["command"].as_str() {
            Some("resync") => {
                let requested: Vec<String> = cmd["kinds"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect();
                let kinds = if requested.is_empty() {
                    self.kinds()
                } else {
                    requested
                };
                let repos = self.repos().await?;
                if self.split {
                    let catalog: Vec<String> = kinds
                        .iter()
                        .filter(|k| k.as_str() != "file")
                        .cloned()
                        .collect();
                    for repo in &repos {
                        if !catalog.is_empty() {
                            for path in self.paths.clone() {
                                self.emit_docs(repo, &path, &catalog, out).await?;
                            }
                        }
                        if kinds.iter().any(|k| k == "file") {
                            for path in self.files.clone() {
                                self.emit_file(repo, &path, out).await?;
                            }
                        }
                    }
                    for kind in &kinds {
                        out.snapshot_complete(kind);
                    }
                } else {
                    for repo in &repos {
                        for path in self.paths.clone() {
                            self.emit(repo, &path, out).await?;
                        }
                    }
                    out.snapshot_complete("catalog-info");
                }
                Ok(())
            }
            Some("refresh") => {
                let kind = cmd["kind"].as_str().unwrap_or("catalog-info");
                for id in cmd["external_ids"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    if !self.refresh_one(kind, id, out).await? {
                        out.not_found(kind, id);
                    }
                }
                Ok(())
            }
            other => Err(format!("unsupported command {other:?}")),
        }
    }
}

#[tokio::main]
async fn main() {
    match GitFiles::from_env() {
        Ok(src) => run_stdio(src).await,
        Err(e) => {
            eprintln!("seikika-connector-git-files: {e}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_document_catalog_keeps_each_kind() {
        let text = "\
---
apiVersion: backstage.io/v1alpha1
kind: Component
metadata:
  name: payments-api
spec:
  owner: group:payments
---
apiVersion: backstage.io/v1alpha1
kind: API
metadata:
  name: payments
spec:
  owner: group:payments
";
        let docs = yaml_documents(text);
        assert_eq!(docs.len(), 2);
        assert_eq!(catalog_kind(&docs[0]).as_deref(), Some("component"));
        assert_eq!(catalog_kind(&docs[1]).as_deref(), Some("api"));
        assert_eq!(docs[0]["metadata"]["name"], "payments-api");
    }

    /// A split connector over `<tmp>/checkout/web/catalog-info.yaml` holding two components and
    /// an API, and a `README.md` file record. Beside the checkout, outside `root`, lie a
    /// `catalog-info.yaml` naming the component `secret` and a `README.md` that no id may reach.
    fn split_checkout(dir: &str) -> GitFiles {
        let base =
            std::env::temp_dir().join(format!("seikika-git-files-{dir}-{}", std::process::id()));
        let root = base.join("checkout");
        let repo = root.join("web");
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::write(
            repo.join("catalog-info.yaml"),
            "\
---
kind: Component
metadata:
  name: alpha
---
kind: Component
metadata:
  name: beta
---
kind: API
metadata:
  name: alpha
",
        )
        .unwrap();
        std::fs::write(repo.join("README.md"), "# web\n").unwrap();
        std::fs::write(
            base.join("catalog-info.yaml"),
            "kind: Component\nmetadata:\n  name: secret\n",
        )
        .unwrap();
        std::fs::write(base.join("README.md"), "# outside\n").unwrap();
        GitFiles {
            org: "acme".into(),
            paths: vec!["catalog-info.yaml".into()],
            files: vec!["README.md".into()],
            split: true,
            root: Some(root),
            api: String::new(),
            token: None,
            http: reqwest::Client::new(),
        }
    }

    /// Removes the checkout made by `split_checkout` and the files beside it.
    fn remove_checkout(src: GitFiles) {
        std::fs::remove_dir_all(src.root.unwrap().parent().unwrap()).unwrap();
    }

    /// The `record` and `not_found` lines a `refresh` of `ids` of `kind` emits.
    async fn refresh(src: &mut GitFiles, kind: &str, ids: &[&str]) -> Vec<Value> {
        let welcome = json!({"features": ["open"]});
        let mut opened = seikika_connect::sdk::Opened::refresh(&welcome, kind, ids).unwrap();
        let cmd = json!({"command": "refresh", "kind": kind, "external_ids": ids});
        let result = src.handle(&cmd, opened.out()).await;
        opened
            .finish(result)
            .into_iter()
            .filter(|m| m["type"] == "record" || m["type"] == "not_found")
            .map(|mut m| {
                m.as_object_mut().unwrap().remove("command_id");
                m
            })
            .collect()
    }

    #[tokio::test]
    async fn scoped_refresh_of_a_split_document_emits_only_that_id() {
        let mut src = split_checkout("one-id");
        let id = "git:acme/web/catalog-info.yaml#component:alpha";
        let lines = refresh(&mut src, "component", &[id]).await;
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["type"], "record");
        assert_eq!(lines[0]["kind"], "component");
        assert_eq!(lines[0]["externalId"], id);
        assert_eq!(lines[0]["data"]["content"]["metadata"]["name"], "alpha");

        // The API of the same name is another kind; a sibling missing from the file is not found.
        let missing = "git:acme/web/catalog-info.yaml#component:gamma";
        let lines = refresh(&mut src, "component", &[missing]).await;
        assert_eq!(
            lines,
            vec![json!({"type": "not_found", "kind": "component", "externalId": missing})]
        );
        remove_checkout(src);
    }

    #[tokio::test]
    async fn scoped_refresh_of_a_file_emits_only_an_exact_id() {
        let mut src = split_checkout("file-id");
        let id = "git:acme/web/README.md";
        let lines = refresh(&mut src, "file", &[id]).await;
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["externalId"], id);

        // An id with a fragment names no file record, so the file's own record is not emitted.
        let fragment = "git:acme/web/README.md#component:alpha";
        let lines = refresh(&mut src, "file", &[fragment]).await;
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["type"], "not_found");
        assert_eq!(lines[0]["externalId"], fragment);
        remove_checkout(src);
    }

    #[tokio::test]
    async fn scoped_refresh_of_an_unsplit_catalog_emits_only_an_exact_id() {
        let mut src = split_checkout("unsplit-id");
        src.split = false;
        // Without `splitKinds`, the file is one YAML document.
        let file = src.root.as_ref().unwrap().join("web/catalog-info.yaml");
        std::fs::write(file, "kind: Component\nmetadata:\n  name: alpha\n").unwrap();
        let id = "git:acme/web/catalog-info.yaml";
        let lines = refresh(&mut src, "catalog-info", &[id]).await;
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["type"], "record");
        assert_eq!(lines[0]["externalId"], id);

        let fragment = "git:acme/web/catalog-info.yaml#component:alpha";
        let lines = refresh(&mut src, "catalog-info", &[fragment]).await;
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["type"], "not_found");
        remove_checkout(src);
    }

    /// Refreshes `git:acme/<rest>` in each refresh branch and checks that every branch answers
    /// `not_found` and emits nothing. In `rest`, `{file}` stands for the branch's file (the split
    /// catalog id carries a `#component:secret` fragment) and `{base}` for the directory that
    /// holds the checkout.
    async fn assert_rejected(dir: &str, rest: &str) {
        let mut src = split_checkout(dir);
        let base = src.root.as_ref().unwrap().parent().unwrap().to_owned();
        let rest = rest.replace("{base}", base.to_str().unwrap());
        let cases = [
            (
                true,
                "component",
                rest.replace("{file}", "catalog-info.yaml#component:secret"),
            ),
            (true, "file", rest.replace("{file}", "README.md")),
            (
                false,
                "catalog-info",
                rest.replace("{file}", "catalog-info.yaml"),
            ),
        ];
        for (split, kind, rest) in cases {
            src.split = split;
            let id = format!("git:acme/{rest}");
            let lines = refresh(&mut src, kind, &[&id]).await;
            assert_eq!(
                lines,
                vec![json!({"type": "not_found", "kind": kind, "externalId": id})],
                "{kind} {id}"
            );
        }
        remove_checkout(src);
    }

    #[tokio::test]
    async fn refresh_rejects_a_dot_dot_repo() {
        assert_rejected("dotdot-repo", "../{file}").await;
    }

    #[tokio::test]
    async fn refresh_rejects_a_dot_dot_path_segment() {
        assert_rejected("dotdot-path", "web/../../{file}").await;
    }

    #[tokio::test]
    async fn refresh_rejects_a_dot_segment() {
        assert_rejected("dot-repo", "./{file}").await;
        assert_rejected("dot-path", "web/./{file}").await;
    }

    #[tokio::test]
    async fn refresh_rejects_an_empty_segment() {
        assert_rejected("empty-repo", "/web/{file}").await;
        assert_rejected("empty-path", "web/sub//{file}").await;
    }

    #[tokio::test]
    async fn refresh_rejects_an_absolute_path() {
        // `git:acme/web//<base>/...`: the path starts with `/`, which `Path::join` would follow.
        assert_rejected("absolute", "web/{base}/{file}").await;
    }

    #[tokio::test]
    async fn refresh_rejects_a_backslash() {
        assert_rejected("backslash-repo", "..\\{file}").await;
        assert_rejected("backslash-path", "web/..\\..\\{file}").await;
    }

    #[tokio::test]
    async fn refresh_rejects_a_path_the_connector_does_not_read() {
        // Inside the checkout, but in neither `paths` nor `files`: resync never emits it.
        let mut src = split_checkout("unlisted");
        let notes = src.root.as_ref().unwrap().join("web/notes.yaml");
        std::fs::write(notes, "kind: Component\nmetadata:\n  name: secret\n").unwrap();
        let cases = [
            (
                true,
                "component",
                "git:acme/web/notes.yaml#component:secret",
            ),
            (true, "file", "git:acme/web/notes.yaml"),
            (false, "catalog-info", "git:acme/web/notes.yaml"),
            // A `files` entry names no catalog document, and a `paths` entry no `file` record.
            (true, "component", "git:acme/web/README.md#component:alpha"),
            (false, "catalog-info", "git:acme/web/README.md"),
            (true, "file", "git:acme/web/catalog-info.yaml"),
        ];
        for (split, kind, id) in cases {
            src.split = split;
            let lines = refresh(&mut src, kind, &[id]).await;
            assert_eq!(
                lines,
                vec![json!({"type": "not_found", "kind": kind, "externalId": id})],
                "{kind} {id}"
            );
        }
        remove_checkout(src);
    }

    /// A stand-in for the GitHub contents API on a local port: it answers every request with
    /// one YAML component as base64 `content` and records the request paths.
    async fn contents_api() -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let paths = seen.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut request = Vec::new();
                let mut buf = [0u8; 1024];
                while !request.ends_with(b"\r\n\r\n") {
                    let n = stream.read(&mut buf).await.unwrap();
                    if n == 0 {
                        break;
                    }
                    request.extend_from_slice(&buf[..n]);
                }
                let line = String::from_utf8_lossy(&request)
                    .lines()
                    .next()
                    .map(str::to_owned);
                let path = line.and_then(|l| l.split(' ').nth(1).map(str::to_owned));
                paths.lock().unwrap().push(path.unwrap_or_default());
                // "kind: Component\nmetadata:\n  name: alpha\n"
                let body =
                    r#"{"content": "a2luZDogQ29tcG9uZW50Cm1ldGFkYXRhOgogIG5hbWU6IGFscGhhCg=="}"#;
                let response = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(response.as_bytes()).await.unwrap();
            }
        });
        (url, seen)
    }

    #[tokio::test]
    async fn refresh_in_github_mode_requests_only_plain_ids() {
        let (api, seen) = contents_api().await;
        let mut src = GitFiles {
            org: "acme".into(),
            paths: vec!["catalog-info.yaml".into()],
            files: Vec::new(),
            split: false,
            root: None,
            api,
            token: None,
            http: reqwest::Client::builder().no_proxy().build().unwrap(),
        };
        let id = "git:acme/web/catalog-info.yaml";
        let lines = refresh(&mut src, "catalog-info", &[id]).await;
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["type"], "record");
        assert_eq!(lines[0]["data"]["content"]["metadata"]["name"], "alpha");
        assert_eq!(
            *seen.lock().unwrap(),
            vec!["/repos/acme/web/contents/catalog-info.yaml"]
        );

        // URL normalisation would turn these into requests for other repositories' files.
        for id in [
            "git:acme/../other/contents/catalog-info.yaml",
            "git:acme/web/../../other/contents/catalog-info.yaml",
            "git:acme/%2e%2e/catalog-info.yaml",
            "git:acme/web?ref=x/catalog-info.yaml",
        ] {
            let lines = refresh(&mut src, "catalog-info", &[id]).await;
            assert_eq!(
                lines,
                vec![json!({"type": "not_found", "kind": "catalog-info", "externalId": id})]
            );
        }
        assert_eq!(seen.lock().unwrap().len(), 1, "{:?}", seen.lock().unwrap());
    }

    #[test]
    fn external_ids_name_org_repo_and_path() {
        assert_eq!(
            ext("acme", "web", "catalog-info.yaml"),
            "git:acme/web/catalog-info.yaml"
        );
    }

    #[test]
    fn contents_api_base64_decodes_across_line_breaks_and_padding() {
        // GitHub wraps base64 content at 60 characters and pads with `=`.
        assert_eq!(decode_base64("b3duZXI6\nIHRlYW0tYQ=="), "owner: team-a");
        assert_eq!(decode_base64(""), "");
        assert_eq!(decode_base64("YQ"), "a");
    }
}
