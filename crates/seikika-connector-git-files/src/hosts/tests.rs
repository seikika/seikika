//! Each host against a server that answers in the shapes the real one was seen to send, or, for
//! Bitbucket Data Center and refused requests, that its documentation describes. The runs against
//! real servers are in `experiments/real-integrations/code-hosts`.

use super::*;
use crate::GitFiles;
use seikika_connect::sdk::{Opened, Source as _};
use serde_json::json;
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};

struct Answer(u16, &'static str, String);

fn ok(body: Value) -> Answer {
    Answer(200, "content-type: application/json", body.to_string())
}

fn raw(body: &str) -> Answer {
    Answer(200, "content-type: application/octet-stream", body.into())
}

fn no(status: u16, body: Value) -> Answer {
    Answer(status, "content-type: application/json", body.to_string())
}

type Seen = Arc<Mutex<Vec<String>>>;

/// Serve `answer`, which gets `METHOD path`, and note every request with its credentials.
async fn serve(answer: impl Fn(&str) -> Answer + Send + Sync + 'static) -> (String, Seen) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = Seen::default();
    let (notes, answer) = (seen.clone(), Arc::new(answer));
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let (notes, answer) = (notes.clone(), answer.clone());
            tokio::spawn(async move {
                let mut stream = BufReader::new(stream);
                let (mut head, mut size, mut auth) = (String::new(), 0, String::new());
                stream.read_line(&mut head).await.unwrap();
                loop {
                    let mut line = String::new();
                    stream.read_line(&mut line).await.unwrap();
                    let (name, value) = line.trim().split_once(": ").unwrap_or_default();
                    match name {
                        "" => break,
                        "content-length" => size = value.parse().unwrap(),
                        "authorization" => auth = value.to_owned(),
                        _ => {}
                    }
                }
                let mut body = vec![0; size];
                stream.read_exact(&mut body).await.unwrap();
                let request = head.rsplit_once(' ').unwrap().0.to_owned();
                notes.lock().unwrap().push(format!("{request} {auth}"));
                let Answer(status, headers, body) = answer(&request);
                let size = body.len();
                let answer = format!(
                    "HTTP/1.1 {status} X\r\n{headers}\r\ncontent-length: {size}\r\nconnection: \
                     close\r\n\r\n{body}"
                );
                stream.write_all(answer.as_bytes()).await.unwrap();
            });
        }
    });
    (url, seen)
}

fn take(seen: &Seen) -> Vec<String> {
    std::mem::take(&mut seen.lock().unwrap())
}

fn remote(cfg: Value) -> Remote {
    let org = cfg["org"].as_str().unwrap().to_owned();
    Remote::from_config(&cfg, &org).unwrap().unwrap()
}

fn refused(cfg: Value) -> String {
    Remote::from_config(&cfg, "acme").err().expect("refused")
}

async fn text_of(remote: &Remote, repo: &str, path: &str) -> Option<String> {
    let found = remote.file(repo, path, 1000).await;
    let found = found.unwrap_or_else(|e| match e {
        ReadError::File(e) | ReadError::Unread(e) | ReadError::Source(e) => panic!("{e}"),
    });
    found.map(|b| String::from_utf8(b.to_vec()).unwrap())
}

async fn failure(remote: &Remote, repo: &str, path: &str) -> String {
    match remote.file(repo, path, 1000).await {
        Err(ReadError::Source(e)) => e,
        Err(ReadError::File(e) | ReadError::Unread(e)) => panic!("only the file: {e}"),
        Ok(found) => panic!("read, or taken for missing: {found:?}"),
    }
}

/// Every host that [`on_disk`] stands in for.
pub(crate) const HOSTS: [&str; 4] = [
    "gitlab",
    "azure-devops",
    "bitbucket-cloud",
    "bitbucket-data-center",
];

type Files = BTreeMap<String, String>;

/// The repositories in the directory `root`, each at a commit named after its content.
fn snapshot(root: &std::path::Path) -> BTreeMap<String, (String, Files)> {
    use std::hash::{DefaultHasher, Hash as _, Hasher as _};
    fn add(base: &std::path::Path, dir: &std::path::Path, files: &mut Files) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                add(base, &path, files);
            } else {
                let name = path.strip_prefix(base).unwrap().to_str().unwrap();
                files.insert(name.to_owned(), std::fs::read_to_string(&path).unwrap());
            }
        }
    }
    let repos = std::fs::read_dir(root).unwrap().map(|entry| {
        let (dir, mut files) = (entry.unwrap().path(), Files::new());
        add(&dir, &dir, &mut files);
        let mut hash = DefaultHasher::new();
        files.hash(&mut hash);
        let name = dir.file_name().unwrap().to_str().unwrap().to_owned();
        (name, (format!("{:016x}", hash.finish()), files))
    });
    repos.collect()
}

/// How `host` lists these repositories.
fn listed(host: &str, repos: &BTreeMap<String, (String, Files)>) -> Value {
    let each = repos.iter();
    match host {
        "gitlab" => {
            let nodes = each.map(|(name, (sha, _))| {
                json!({"id": format!("gid://gitlab/Project/{name}"), "group": {"id": "g"},
                    "fullPath": format!("acme/{name}"), "repository": {"rootRef": "main",
                    "empty": false, "tree": {"lastCommit": {"sha": sha}}}})
            });
            let nodes: Vec<Value> = nodes.collect();
            json!({"data": {"group": {"fullPath": "acme", "projects":
                {"pageInfo": {"hasNextPage": false}, "nodes": nodes}}}})
        }
        "azure-devops" => {
            let list = each.map(|(name, _)| {
                json!({"id": name, "name": name, "project": {"id": "p", "name": "PAY"},
                    "defaultBranch": "refs/heads/main"})
            });
            json!({"value": list.collect::<Vec<_>>()})
        }
        "bitbucket-cloud" => {
            let list = each.map(|(name, (sha, _))| {
                json!({"slug": name, "mainbranch": {"name": "main", "target": {"hash": sha}}})
            });
            json!({"values": list.collect::<Vec<_>>()})
        }
        _ => {
            let list = each.map(
                |(name, _)| json!({"slug": name, "project": {"key": "PAY", "type": "NORMAL"}}),
            );
            json!({"isLastPage": true, "values": list.collect::<Vec<_>>()})
        }
    }
}

/// The paths that differ between two commits, as Bitbucket Cloud says it.
fn differ(new: &Files, old: &Files) -> Value {
    let paths: std::collections::BTreeSet<&String> = new.keys().chain(old.keys()).collect();
    let changed = paths.into_iter().filter(|p| new.get(*p) != old.get(*p));
    let changed = changed.map(|p| match (old.get(p), new.get(p)) {
        (Some(_), Some(_)) => {
            json!({"status": "modified", "old": {"path": p}, "new": {"path": p}})
        }
        (None, _) => json!({"status": "added", "new": {"path": p}}),
        _ => json!({"status": "removed", "old": {"path": p}}),
    });
    json!({"values": changed.collect::<Vec<_>>()})
}

/// Serve the repositories in the directory `root` as `host` would. Every request sees them as they
/// are then, and an earlier commit can still be read. Files are read by path, not listed.
pub(crate) async fn on_disk(host: &'static str, root: std::path::PathBuf) -> String {
    let commits: Mutex<BTreeMap<String, Files>> = Mutex::default();
    let (url, _) = serve(move |request| {
        let repos = snapshot(&root);
        let mut commits = commits.lock().unwrap();
        for (sha, files) in repos.values() {
            commits.insert(sha.clone(), files.clone());
        }
        let (at, query) = request.split_once('?').unwrap_or((request, ""));
        let at: Vec<&str> = at.split('/').skip(1).collect();
        let sha_of = |name: &str| &repos[name].0;
        let (sha, path) = match (host, at.as_slice()) {
            ("gitlab", ["api", "graphql"])
            | ("azure-devops", ["acme", "_apis", "git", "repositories"])
            | ("bitbucket-cloud", ["repositories", "acme"])
            | ("bitbucket-data-center", ["rest", "api", "1.0", "repos"]) => {
                return ok(listed(host, &repos));
            }
            ("azure-devops", [.., name, "refs"]) => {
                let head = json!({"name": "refs/heads/main", "objectId": sha_of(name)});
                return ok(json!({"value": [head]}));
            }
            ("bitbucket-data-center", [.., name, "commits"]) => {
                return ok(json!({"values": [{"id": sha_of(name)}]}));
            }
            ("bitbucket-cloud", [.., "diffstat", between]) => {
                let (new, old) = between.split_once("..").unwrap();
                return ok(differ(&commits[new], &commits[old]));
            }
            ("gitlab", [.., "files", path, "raw"]) => {
                (query.strip_prefix("ref=").unwrap(), decode(path))
            }
            ("azure-devops", [.., "items"]) => {
                let of = |key: &str| query.split('&').find_map(|q| q.strip_prefix(key)).unwrap();
                let path = decode(of("path="));
                (of("versionDescriptor.version="), path[1..].to_owned())
            }
            ("bitbucket-cloud", ["repositories", _, _, "src", sha, path @ ..]) => {
                (*sha, decode(&path.join("/")))
            }
            ("bitbucket-data-center", [_, _, _, _, _, _, _, "raw", path @ ..]) => {
                (query.strip_prefix("at=").unwrap(), decode(&path.join("/")))
            }
            _ => panic!("{host} was asked {request}"),
        };
        match commits[sha].get(&path) {
            Some(text) => raw(text),
            None => no(
                404,
                match host {
                    "gitlab" => json!({"message": "404 File Not Found"}),
                    "azure-devops" => json!({"typeKey": "GitItemNotFoundException"}),
                    "bitbucket-cloud" => {
                        json!({"error": {"message": format!("No such file or directory: {path}")}})
                    }
                    _ => json!({"errors": [{"exceptionName":
                        "com.atlassian.bitbucket.content.NoSuchPathException"}]}),
                },
            ),
        }
    })
    .await;
    url
}

/// A connector with the settings `more` that reads `host` at the address of [`on_disk`].
pub(crate) fn source_on(host: &str, url: &str, mut more: Value) -> GitFiles {
    more["host"] = host.into();
    more["org"] = "acme".into();
    if host != "bitbucket-cloud" {
        more["url"] = url.into();
    }
    let mut source = GitFiles::from_config(&more).unwrap();
    if let Some(Kind::Cloud(cloud)) = source.remote.as_mut().map(|r| &mut r.kind) {
        cloud.api = url.into();
    }
    source
}

#[test]
fn settings_that_would_be_misread_are_refused() {
    for (cfg, said) in [
        (json!({"host": "gitea"}), "is not one of"),
        (json!({"groups": ["a"]}), "needs a `host`"),
        (json!({"host": "gitlab", "root": "/srv"}), "not both"),
        (
            json!({"host": "gitlab", "projects": ["a"]}),
            "no setting `projects`",
        ),
        (
            json!({"host": "gitlab", "groups": ["*"]}),
            "a server of your own",
        ),
        (
            json!({"host": "gitlab", "groups": ["a/*"], "url": "https://g.example"}),
            "full paths",
        ),
        (
            json!({"host": "gitlab", "url": "https://u:p@g.example"}),
            "credentials",
        ),
        (
            json!({"host": "gitlab", "url": "g.example"}),
            "not a valid URL",
        ),
        (
            json!({"host": "bitbucket-data-center"}),
            "needs the server's `url`",
        ),
        (
            json!({"host": "bitbucket-cloud", "username": "a"}),
            "needs a `token`",
        ),
        (
            json!({"host": "bitbucket-cloud", "projects": ["a\" OR 1"]}),
            "not a project key",
        ),
        (
            json!({"host": "azure-devops", "clientId": "a"}),
            "go together",
        ),
        (
            json!({"host": "azure-devops", "skipRepos": "a"}),
            "a list of names",
        ),
    ] {
        let message = refused(cfg.clone());
        assert!(message.contains(said), "{cfg}: {message}");
    }
}

/// Azure DevOps with a repository `Web Shop/api` at commit `c1`, and `commits` for later ones.
fn azure(request: &str, head: &str) -> Answer {
    let (path, query) = request[4..].split_once('?').unwrap();
    let missing = json!({"typeKey": "GitItemNotFoundException", "message": "TF401174: no item"});
    match path {
        "/acme/_apis/git/repositories" => {
            let repo = |id: &str, name: &str, more: Value| {
                let mut repo = json!({"id": id, "name": name, "project": {"name": "Web Shop", "id": "p"},
                    "defaultBranch": "refs/heads/main", "isDisabled": false,
                    "webUrl": format!("https://dev.azure.com/acme/Web%20Shop/_git/{name}")});
                let fields = more.as_object().unwrap().clone();
                repo.as_object_mut().unwrap().extend(fields);
                repo
            };
            ok(json!({"value": [
                repo("1", "api", json!({})),
                repo("2", "off", json!({"isDisabled": true})),
                repo("3", "new", json!({"defaultBranch": null})),
                repo("4", "copy", json!({"isFork": true})),
            ]}))
        }
        "/acme/p/_apis/git/repositories/1/refs" => ok(json!({"value": [
            {"name": "refs/heads/main", "objectId": head},
            {"name": "refs/heads/main-2", "objectId": "wrong"}]})),
        "/acme/p/_apis/git/repositories/1/items" => {
            assert!(query.contains(&format!("version={head}")), "{query}");
            if query.contains("scopePath=%2Fdocs") {
                let item = |path: &str, id: &str| json!({"path": path, "objectId": id, "gitObjectType": "blob"});
                let mut link = item("/docs/link.md", "l");
                link["isSymLink"] = true.into();
                return ok(json!({"value": [
                    {"path": "/docs", "gitObjectType": "tree", "isFolder": true},
                    item("/docs/a.md", "a1"), item("/docs/.hidden.md", "h"), link,
                    item("/docs/b.md", if head == "c1" { "b1" } else { "b2" })]}));
            }
            match query.rsplit_once("path=%2F").unwrap().1 {
                "docs%2Fa.md" => raw("A"),
                "docs%2Fb.md" => raw(head),
                "docs" => ok(json!({"path": "/docs", "isFolder": true})),
                "gone" => no(404, json!({"typeKey": "GitRepositoryNotFoundException"})),
                _ => no(404, missing),
            }
        }
        _ => no(500, json!({"message": path})),
    }
}

#[tokio::test]
async fn azure_devops_is_read_at_one_commit_and_only_changes_again() {
    let head = Arc::new(Mutex::new("c1"));
    let now = head.clone();
    let (url, seen) = serve(move |r| azure(r, *now.lock().unwrap())).await;
    let config = json!({"host": "azure-devops", "org": "acme", "url": url, "token": "pat",
        "skipForks": true});
    let azure = remote(config);
    let names: Vec<String> = azure.repos().await.unwrap().keys().cloned().collect();
    assert_eq!(names, ["Web Shop/api", "Web Shop/new"]);
    let docs = azure.under("Web Shop/api", "docs").await.unwrap();
    assert_eq!(docs.paths("docs"), ["docs/a.md", "docs/b.md"]);
    assert_eq!(
        text_of(&azure, "Web Shop/api", "docs/a.md")
            .await
            .as_deref(),
        Some("A")
    );
    assert_eq!(
        text_of(&azure, "Web Shop/api", "docs/b.md")
            .await
            .as_deref(),
        Some("c1")
    );
    assert_eq!(text_of(&azure, "Web Shop/api", "nope").await, None);
    assert_eq!(
        text_of(&azure, "Web Shop/api", "docs").await,
        None,
        "a folder"
    );
    assert_eq!(
        text_of(&azure, "Web Shop/new", "nope").await,
        None,
        "no commits"
    );
    let said = failure(&azure, "Web Shop/api", "gone").await;
    assert!(said.contains("404"), "{said}");
    // An empty user and the token, as a personal access token is sent.
    assert!(take(&seen).iter().all(|r| r.ends_with("Basic OnBhdA==")));
    assert_eq!(
        azure.web_url("Web Shop/api", "docs/a b.md").unwrap(),
        "https://dev.azure.com/acme/Web%20Shop/_git/api?path=%2Fdocs%2Fa+b.md"
    );
    let address = "https://dev.azure.com/acme/Web%20Shop/_git/api?path=/docs/adr&version=GBmain";
    assert_eq!(
        azure.folder("Web Shop/api", address).as_deref(),
        Some("docs/adr")
    );
    assert_eq!(
        azure.folder("Web Shop/api", &address.replace("/api", "/x")),
        None
    );

    // Nobody waits for the next read, so it shares the commits; another of the kind does not.
    azure.begin(&["one".into()], "background");
    azure.repos().await.unwrap();
    take(&seen);
    azure.begin(&["two".into()], "background");
    azure.under("Web Shop/api", "docs").await.unwrap();
    let again = take(&seen);
    assert!(again.is_empty(), "all known: {again:?}");
    *head.lock().unwrap() = "c2";
    azure.begin(&["one".into()], "background");
    azure.under("Web Shop/api", "docs").await.unwrap();
    assert_eq!(
        text_of(&azure, "Web Shop/api", "docs/a.md")
            .await
            .as_deref(),
        Some("A")
    );
    assert_eq!(
        text_of(&azure, "Web Shop/api", "docs/b.md")
            .await
            .as_deref(),
        Some("c2")
    );
    let files = take(&seen);
    let files: Vec<_> = files.iter().filter(|r| r.contains("octetStream")).collect();
    assert_eq!(files.len(), 1, "only the changed file: {files:?}");
}

#[tokio::test]
async fn a_sign_in_page_is_a_refused_token_and_not_an_answer() {
    for status in [203, 302, 401] {
        let (url, _) =
            serve(move |_| Answer(status, "location: https://x/", "<html>".into())).await;
        let config = json!({"host": "azure-devops", "org": "acme", "url": url, "token": "pat"});
        let said = remote(config).repos().await.unwrap_err();
        assert!(said.contains("the token was refused"), "{status}: {said}");
    }
}

#[tokio::test]
async fn an_entra_application_signs_in_once() {
    let (url, seen) = serve(|request| match request {
        "POST /directory/oauth2/v2.0/token" => {
            ok(json!({"access_token": "short", "expires_in": 3600}))
        }
        "POST /other/oauth2/v2.0/token" => no(
            401,
            json!({"error": "invalid_client",
                "error_description": "AADSTS7000215: Invalid secret. Trace ID: 1 Time: 2"}),
        ),
        _ => ok(json!({"value": []})),
    })
    .await;
    let app = |tenant: &str| {
        let cfg = json!({"tenantId": tenant, "clientId": "id", "clientSecret": "s&t"});
        azure::Entra::new(azure::App::parse(&cfg).unwrap().unwrap(), &url)
    };
    let http = Http::new(http::Auth::Entra(app("directory"))).unwrap();
    for _ in 0..2 {
        http.json(&format!("{url}/list")).await.unwrap();
    }
    let requests = take(&seen);
    assert_eq!(requests.len(), 3, "{requests:?}");
    assert!(requests[1..].iter().all(|r| r.ends_with("Bearer short")));
    let http = Http::new(http::Auth::Entra(app("other"))).unwrap();
    let said = http.json(&url).await.unwrap_err().message;
    assert!(
        said.ends_with("(HTTP 401): AADSTS7000215: Invalid secret."),
        "{said}"
    );
}

#[tokio::test]
async fn bitbucket_cloud_reads_after_a_push_only_what_it_changed() {
    let head = Arc::new(Mutex::new("c1"));
    let now = head.clone();
    let (url, seen) = serve(move |request| {
        let head = *now.lock().unwrap();
        let path = request[4..].split('?').next().unwrap();
        let src = format!("/repositories/acme/web/src/{head}/");
        if path == "/repositories/acme" {
            let web = json!({"href": "https://bitbucket.org/acme/web"});
            return ok(json!({"values": [
                {"slug": "web", "mainbranch": {"name": "main", "target": {"hash": head}},
                 "links": {"html": web}},
                {"slug": "new", "mainbranch": null}]}));
        }
        if path.starts_with("/repositories/acme/web/diffstat/") {
            return ok(json!({"values": [{"status": "modified",
                "old": {"path": "docs/b.md"}, "new": {"path": "docs/b.md"}}]}));
        }
        match path.strip_prefix(&src) {
            Some("docs/") => ok(json!({"values": [
                {"path": "docs/a.md", "type": "commit_file", "attributes": []},
                {"path": "docs/b.md", "type": "commit_file", "attributes": []},
                {"path": "docs/l.md", "type": "commit_file", "attributes": ["link"]},
                {"path": "docs/deep", "type": "commit_directory"}]})),
            Some("docs/a.md") => raw("A"),
            Some("docs/b.md") => raw(head),
            Some("docs") => ok(json!({"values": []})),
            Some("x%20%23y.md") => raw("odd"),
            Some(_) => no(
                404,
                json!({"error": {"message": "No such file or directory: x"}}),
            ),
            None => no(404, json!({"error": {"message": "Commit not found"}})),
        }
    })
    .await;
    let config = json!({"host": "bitbucket-cloud", "org": "acme", "token": "t",
        "username": "me@acme.example"});
    let mut cloud = remote(config);
    let Kind::Cloud(host) = &mut cloud.kind else {
        unreachable!()
    };
    host.api = url;
    let docs = cloud.under("web", "docs").await.unwrap();
    assert_eq!(docs.paths("docs"), ["docs/a.md", "docs/b.md"]);
    for (path, expected) in [
        ("docs/a.md", Some("A")),
        ("docs/b.md", Some("c1")),
        ("x #y.md", Some("odd")),
        ("catalog-info.yaml", None),
        ("docs", None),
    ] {
        assert_eq!(
            text_of(&cloud, "web", path).await.as_deref(),
            expected,
            "{path}"
        );
    }
    assert_eq!(text_of(&cloud, "new", "catalog-info.yaml").await, None);
    assert!(take(&seen)[0].ends_with("Basic bWVAYWNtZS5leGFtcGxlOnQ="));
    *head.lock().unwrap() = "c2";
    cloud.begin(&[], "interactive");
    cloud.under("web", "docs").await.unwrap();
    assert_eq!(
        text_of(&cloud, "web", "docs/a.md").await.as_deref(),
        Some("A")
    );
    assert_eq!(
        text_of(&cloud, "web", "docs/b.md").await.as_deref(),
        Some("c2")
    );
    assert_eq!(text_of(&cloud, "web", "catalog-info.yaml").await, None);
    let requests = take(&seen);
    assert_eq!(
        requests.len(),
        3,
        "the list, the changes, one file: {requests:?}"
    );
    assert_eq!(
        cloud.web_url("web", "docs/a.md").unwrap(),
        "https://bitbucket.org/acme/web/src/HEAD/docs/a.md"
    );
    let address = "https://bitbucket.org/acme/web/src/main/docs/adr/";
    assert_eq!(cloud.folder("web", address).as_deref(), Some("docs/adr"));
}

#[tokio::test]
async fn bitbucket_data_center_pages_and_skips_personal_projects() {
    let (url, seen) = serve(|request| {
        let error = |name: &str| {
            let class = format!("com.atlassian.bitbucket.{name}");
            no(404, json!({"errors": [{"message": "m", "exceptionName": class}]}))
        };
        let last = |values: Value| ok(json!({"values": values, "isLastPage": true}));
        let path = request[4..].strip_prefix("/rest/api/1.0").unwrap();
        let repo = |key: &str, kind: &str, slug: &str| {
            json!({"slug": slug, "project": {"key": key, "type": kind}})
        };
        match path {
            "/repos?limit=1000&start=0" => ok(json!({"values": [repo("PAY", "NORMAL", "api")],
                "isLastPage": false, "nextPageStart": 1})),
            "/repos?limit=1000&start=1" => {
                let mut old = repo("PAY", "NORMAL", "old");
                old["archived"] = true.into();
                last(json!([repo("PAY", "NORMAL", "new"), repo("~ME", "PERSONAL", "mine"), old]))
            }
            "/projects/PAY/repos/api/commits?limit=1" => last(json!([{"id": "c1"}])),
            "/projects/PAY/repos/new/commits?limit=1" => {
                error("repository.NoDefaultBranchException")
            }
            "/projects/PAY/repos/api/files/docs?at=c1&limit=1000&start=0" => {
                last(json!(["a.md", "deep/b.md"]))
            }
            "/projects/PAY/repos/api/raw/docs/a.md?at=c1" => raw("A"),
            "/projects/PAY/repos/api/raw/gone?at=c1" => error("repository.NoSuchRepositoryException"),
            _ => error("content.NoSuchPathException"),
        }
    })
    .await;
    let config = json!({"host": "bitbucket-data-center", "org": "acme", "url": url, "token": "t"});
    let server = remote(config);
    let names: Vec<String> = server.repos().await.unwrap().keys().cloned().collect();
    assert_eq!(names, ["PAY/api", "PAY/new"]);
    let docs = server.under("PAY/api", "docs").await.unwrap();
    assert_eq!(docs.paths("docs"), ["docs/a.md", "docs/deep/b.md"]);
    assert_eq!(
        server.under("PAY/api", "none").await.unwrap().files.len(),
        0
    );
    assert_eq!(
        text_of(&server, "PAY/api", "docs/a.md").await.as_deref(),
        Some("A")
    );
    assert_eq!(text_of(&server, "PAY/api", "catalog-info.yaml").await, None);
    assert_eq!(text_of(&server, "PAY/new", "catalog-info.yaml").await, None);
    let said = failure(&server, "PAY/api", "gone").await;
    assert!(said.contains("404"), "{said}");
    assert!(take(&seen).iter().all(|r| r.ends_with("Bearer t")));
    let link = format!("{url}/projects/PAY/repos/api/browse/docs/adr");
    assert_eq!(server.web_url("PAY/api", "docs/adr").unwrap(), link);
    assert_eq!(server.folder("PAY/api", &link).as_deref(), Some("docs/adr"));
}

/// A GitLab group with one project, `payments/api`, whose descriptor is `text`.
fn gitlab(request: &str, text: &str) -> Answer {
    if request == "POST /api/graphql" {
        let project = json!({"id": "gid://gitlab/Project/7", "fullPath": "Acme/payments/api",
            "webUrl": "https://gitlab.example/Acme/payments/api", "group": {"id": "g"},
            "repository": {"rootRef": "release/1", "tree": {"lastCommit": {"sha": "c1"}}}});
        return ok(json!({"data": {"group": {"fullPath": "Acme", "projects": {
            "pageInfo": {"hasNextPage": false}, "nodes": [project]}}}}));
    }
    assert_eq!(
        request,
        "GET /api/v4/projects/7/repository/files/catalog-info.yaml/raw?ref=c1"
    );
    raw(text)
}

#[tokio::test]
async fn a_project_in_a_subgroup_has_ids_that_can_be_refreshed() {
    let text = "kind: Component\nmetadata: {name: api}\n";
    let (url, _) = serve(|request| gitlab(request, text)).await;
    let config = json!({"host": "gitlab", "org": "acme", "url": url, "splitKinds": true});
    let mut source = GitFiles::from_config(&config).unwrap();
    let id = "git:acme/payments%2Fapi/catalog-info.yaml#component:api";
    for (asked, kind) in [
        (id, "record"),
        (
            "git:acme/payments/api/catalog-info.yaml#component:api",
            "not_found",
        ),
        (
            "git:acme/..%2Fapi/catalog-info.yaml#component:api",
            "not_found",
        ),
    ] {
        let welcome = json!({"features": ["open"]});
        let mut opened = Opened::refresh(&welcome, "component", &[asked]).unwrap();
        let command = json!({"command": "refresh", "kind": "component", "external_ids": [asked]});
        let result = source.handle(&command, opened.out()).await;
        let lines = opened.finish(result);
        let line = lines.iter().find(|m| m["externalId"] == asked);
        assert_eq!(line.unwrap()["type"], kind, "{lines:?}");
    }
    let host = source.remote.as_ref().unwrap();
    let address = "https://gitlab.example/acme/payments/api/-/tree/release/1/docs/adr";
    assert_eq!(
        host.folder("payments/api", address).as_deref(),
        Some("docs/adr")
    );
    let other = address.replace("release/1", "main");
    assert_eq!(
        host.folder("payments/api", &other).as_deref(),
        Some("docs/adr")
    );
    let elsewhere = address.replace("gitlab.example", "evil.example");
    assert_eq!(host.folder("payments/api", &elsewhere), None);
}

#[tokio::test]
async fn half_an_answer_and_no_repositories_are_failures() {
    let project = |repository: Value| {
        json!({"data": {"group": {"fullPath": "acme", "projects": {
            "pageInfo": {"hasNextPage": false}, "nodes": [{"id": "gid://gitlab/Project/7",
            "fullPath": "acme/api", "group": {"id": "g"}, "repository": repository}]}}}})
    };
    let mut timed_out = project(json!({"empty": false, "tree": null}));
    let no_commit = timed_out.clone();
    timed_out["errors"] = json!([{"message": "Timeout on Project.repository"}]);
    let none = json!({"data": {"group": {"fullPath": "acme", "projects": {
        "pageInfo": {"hasNextPage": false}, "nodes": []}}}});
    for (answer, said) in [
        (timed_out, "Timeout on Project.repository"),
        (no_commit, "did not name its newest commit"),
        (none, "lists no repository"),
        (json!({"data": {"group": null}}), "no GitLab group acme"),
        (json!([]), "no GitLab group acme"),
    ] {
        let (url, _) = serve(move |_| ok(answer.clone())).await;
        let config = json!({"host": "gitlab", "org": "acme", "url": url});
        let message = remote(config).repos().await.unwrap_err();
        assert!(message.contains(said), "{message}");
    }
}

#[tokio::test]
async fn a_pattern_that_fits_no_repository_is_not_an_empty_catalog() {
    let (url, _) = serve(|request| gitlab(request, "")).await;
    let config = json!({"host": "gitlab", "org": "acme", "url": url, "repos": ["paymnts/**"]});
    let message = remote(config).repos().await.unwrap_err();
    assert!(message.contains("leave none"), "{message}");
}

#[tokio::test]
async fn a_short_wait_is_kept_here_and_a_long_one_by_the_portal() {
    let count = Arc::new(Mutex::new(0));
    let (url, seen) = serve(move |request| {
        let mut count = count.lock().unwrap();
        *count += 1;
        match *count {
            1 => Answer(429, "retry-after: 1", String::new()),
            2 | 3 => gitlab(request, "kind: Component\nmetadata: {name: api}\n"),
            _ => Answer(429, "retry-after: 900", String::new()),
        }
    })
    .await;
    let config = json!({"host": "gitlab", "org": "acme", "url": url, "splitKinds": true});
    let mut source = GitFiles::from_config(&config).unwrap();
    let mut ends = Vec::new();
    for _ in 0..2 {
        let welcome = json!({"features": ["open", "retry"]});
        let mut opened = Opened::resync(&welcome, &["component"]).unwrap();
        let command = json!({"command": "resync", "kinds": ["component"]});
        let result = source.handle(&command, opened.out()).await;
        ends.push(opened.finish(result));
    }
    let done = ends[0].last().unwrap();
    assert_eq!(done["status"], "succeeded", "{done}");
    let failed = ends[1].last().unwrap();
    assert_eq!(failed["status"], "failed", "{failed}");
    assert_eq!(failed["errors"][0]["retry_after"], 900, "{failed}");
    assert!(ends[1].iter().all(|m| m["type"] != "snapshot_complete"));
    assert_eq!(take(&seen).len(), 4, "asked once more, not again and again");
}

/// Read a public repository of a real host and compare every file with a clone of it.
///
/// `CODE_HOST` is `{"config": {…}, "repo": "name", "clone": "/dir", "before": "<commit>"}`. With
/// `before`, an earlier commit is read first, so that what is carried over is compared too.
#[tokio::test]
#[ignore = "experiments/real-integrations/code-hosts/public.sh runs this against public repositories"]
async fn a_public_repository_equals_its_clone() {
    let given: Value = serde_json::from_str(&std::env::var("CODE_HOST").unwrap()).unwrap();
    let host = remote(given["config"].clone());
    let name = given["repo"].as_str().unwrap();
    let git = |args: &[&str]| {
        let clone = given["clone"].as_str().unwrap();
        let mut git = std::process::Command::new("git");
        let run = git.args(["-C", clone]).args(args).output().unwrap();
        assert!(run.status.success(), "{args:?}");
        run.stdout
    };
    let list = |at: &str| -> BTreeMap<String, Vec<u8>> {
        let lines = String::from_utf8(git(&["ls-tree", "-rz", at])).unwrap();
        let files = lines.split('\0').filter(|l| l.starts_with("100"));
        let paths = files.map(|l| l.split_once('\t').unwrap().1.to_owned());
        paths
            .map(|p| (p.clone(), git(&["show", &format!("{at}:{p}")])))
            .collect()
    };
    let commits = given["before"].as_str().into_iter().chain(["HEAD"]);
    for commit in commits {
        let at = String::from_utf8(git(&["rev-parse", commit])).unwrap();
        host.begin(&[], "interactive");
        if commit != "HEAD" {
            let mut repo = host.repo(name).await.unwrap();
            repo.head = Some(at.trim().to_owned());
            let repos = BTreeMap::from([(name.to_owned(), repo)]);
            host.look.lock().unwrap().repos = Some(Arc::new(repos));
        }
        let expected = list(commit);
        let listing = host.under(name, "").await.unwrap();
        let found: Vec<&String> = listing.files.keys().collect();
        assert_eq!(found, expected.keys().collect::<Vec<_>>());
        let only = given["only"].as_str().unwrap_or_default();
        for (path, bytes) in expected.iter().filter(|(p, _)| p.starts_with(only)) {
            let read = host.file(name, path, 8 << 20).await;
            let read = read.unwrap_or_else(|_| panic!("{path} failed")).unwrap();
            assert!(*read == **bytes, "{path} differs");
        }
        let absent = host.file(name, "no/such.yaml", 9).await;
        assert!(matches!(absent, Ok(None)));
        println!("{commit}: {} files equal", expected.len());
    }
}
