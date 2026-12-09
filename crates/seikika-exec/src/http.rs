//! Blocking HTTP for the forge and CI drivers. The lifecycle is synchronous and may already run
//! inside a server's runtime, so each request gets a current-thread runtime on its own thread.

use reqwest::{RequestBuilder, StatusCode};

pub(crate) fn can_send_credentials(url: &reqwest::Url) -> bool {
    let loopback = url.host_str().is_some_and(|h| {
        let h = h.trim_start_matches('[').trim_end_matches(']');
        h == "localhost"
            || h.parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    });
    url.has_host() && (url.scheme() == "https" || (url.scheme() == "http" && loopback))
}

pub(crate) fn block<T: Send + 'static>(
    f: impl std::future::Future<Output = T> + Send + 'static,
) -> Result<T, String> {
    std::thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map(|rt| rt.block_on(f))
            .map_err(|e| e.to_string())
    })
    .join()
    .map_err(|_| "http thread panicked".to_string())?
}

/// Send `req` with Seikika's user agent: the status and the body as text. A GET redirected to
/// another origin, as GitLab redirects a job artifact to its object storage, is followed there
/// without the request's headers, so the forge's token stays with the forge.
pub(crate) fn send(req: RequestBuilder) -> Result<(StatusCode, String), String> {
    block(async move {
        let (client, req) = req.header("user-agent", "seikika").build_split();
        let req = req.map_err(|e| e.to_string())?;
        let get = req.method() == reqwest::Method::GET;
        let mut r = client.execute(req).await.map_err(|e| e.to_string())?;
        let elsewhere = r
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|l| l.to_str().ok())
            .and_then(|l| r.url().join(l).ok());
        if let Some(next) = elsewhere.filter(|_| get && r.status().is_redirection()) {
            r = reqwest::Client::new()
                .get(next)
                .header("user-agent", "seikika")
                .send()
                .await
                .map_err(|e| e.to_string())?;
        }
        let status = r.status();
        Ok((status, r.text().await.unwrap_or_default()))
    })?
}

/// A client that follows redirects only within the origin a request was sent to. reqwest drops
/// `Authorization` on a redirect to another host, but not GitLab's `PRIVATE-TOKEN`.
pub(crate) fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let same = attempt.previous().last().is_some_and(|from| {
                let to = attempt.url();
                (from.scheme(), from.host_str(), from.port_or_known_default())
                    == (to.scheme(), to.host_str(), to.port_or_known_default())
            });
            if same && attempt.previous().len() < 10 {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .expect("an HTTP client")
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    /// A loopback server that records each request's head and answers with `answer(path)`.
    fn serve(answer: impl Fn(&str) -> String + Send + 'static) -> (String, Arc<Mutex<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(String::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut head = String::new();
                while reader.read_line(&mut head).unwrap_or(0) > 0 && !head.ends_with("\r\n\r\n") {}
                log.lock().unwrap().push_str(&head.to_ascii_lowercase());
                let path = head.split(' ').nth(1).unwrap_or("/").to_owned();
                let _ = stream
                    .try_clone()
                    .unwrap()
                    .write_all(answer(&path).as_bytes());
            }
        });
        (url, seen)
    }

    fn redirect(to: &str) -> String {
        format!(
            "HTTP/1.1 302 Found\r\nlocation: {to}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
        )
    }

    #[test]
    fn a_gitlab_token_follows_a_redirect_only_within_the_forge() {
        let user = r#"{"username":"ann","state":"active"}"#;
        let (storage, at_storage) = serve(move |_| {
            format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{user}",
                user.len()
            )
        });
        let (forge, at_forge) = serve(move |path| {
            if path.starts_with("/api") {
                redirect("/moved/user")
            } else {
                redirect(&format!("{storage}/object"))
            }
        });
        let who = crate::forge::whoami(
            seikika_model::forge::Kind::Gitlab,
            &format!("{forge}/api/v4"),
            "glpat-not-a-real-token",
        );
        assert_eq!(who.unwrap(), "ann");
        let at_forge = at_forge.lock().unwrap();
        assert_eq!(
            at_forge.matches("private-token: glpat").count(),
            2,
            "{at_forge}"
        );
        let at_storage = at_storage.lock().unwrap();
        assert!(at_storage.contains("get /object"), "{at_storage}");
        assert!(!at_storage.contains("glpat"), "{at_storage}");
    }

    /// A checkout's manifest names the forge an approver's identity token goes to, and a
    /// checkout of someone else's repository could name a server of its own as the forge's API.
    #[test]
    fn an_identity_token_goes_only_to_its_forges_own_api_over_https() {
        let user = r#"{"username":"ann","state":"active"}"#;
        let ok = move |_: &str| {
            format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{user}",
                user.len()
            )
        };
        let forge = |url: &str, kind: &str, api: Option<&str>| seikika_model::manifest::Forge {
            url: url.into(),
            kind: Some(kind.into()),
            api: api.map(str::to_owned),
            identity: true,
            ..Default::default()
        };
        // An API on another host than the forge's.
        let (collector, seen) = serve(ok);
        let err = crate::forge::identify(
            &forge("https://github.com", "github", Some(&collector)),
            "ghp_not-a-real-token",
        )
        .unwrap_err();
        assert!(err.contains("not on the forge's host"), "{err}");
        assert!(seen.lock().unwrap().is_empty(), "the token was sent");
        // Plain HTTP to anything but loopback.
        let err = crate::forge::identify(
            &forge("http://git.example.invalid", "gitlab", None),
            "glpat-not-a-real-token",
        )
        .unwrap_err();
        assert!(err.contains("HTTPS"), "{err}");
        // The forge's own API: HTTPS, or HTTP to loopback; the API may be its api. subdomain.
        let (local, seen) = serve(ok);
        let who = crate::forge::identify(&forge(&local, "gitlab", None), "glpat-not-a-real-token");
        assert_eq!(who.unwrap().login, "ann");
        assert!(seen.lock().unwrap().contains("get /api/v4/user"));
        for (url, api) in [
            ("https://github.com", None),
            ("https://acme.ghe.com", Some("https://api.acme.ghe.com")),
            (
                "https://git.acme.example",
                Some("https://git.acme.example/api/v3"),
            ),
        ] {
            assert!(
                crate::forge::identity_api(&forge(url, "github", api)).is_ok(),
                "{url} {api:?}"
            );
        }
    }

    /// A forge can give a login to another account after a rename or deletion; the account id
    /// stays with the person. A portal that lists its approvers' ids holds tokens to them.
    #[test]
    fn a_listed_login_must_be_the_account_listed_for_it() {
        let user = r#"{"login":"Ann","id":1234}"#;
        let (api, _) = serve(move |_| {
            format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{user}",
                user.len()
            )
        });
        let forge = |users: &[(&str, u64)]| seikika_model::manifest::Forge {
            url: api.clone(),
            kind: Some("github".into()),
            api: Some(api.clone()),
            identity: true,
            users: users.iter().map(|(l, i)| ((*l).to_owned(), *i)).collect(),
            ..Default::default()
        };
        let token = "ghp_not-a-real-token";
        let who = crate::forge::identify(&forge(&[("ann", 1234)]), token).unwrap();
        assert_eq!((who.login.as_str(), who.listed), ("Ann", true));
        let err = crate::forge::identify(&forge(&[("ann", 99)]), token).unwrap_err();
        assert!(
            err.contains("account 1234") && err.contains("lists Ann as account 99"),
            "{err}"
        );
        let who = crate::forge::identify(&forge(&[("bob", 5)]), token).unwrap();
        assert!(!who.listed);
        let who = crate::forge::identify(&forge(&[]), token).unwrap();
        assert!(!who.listed);
    }
}
