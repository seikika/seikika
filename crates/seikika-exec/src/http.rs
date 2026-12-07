//! Blocking HTTP for the forge and CI drivers. The lifecycle is synchronous and may already run
//! inside a server's runtime, so each request gets a current-thread runtime on its own thread.

use reqwest::{RequestBuilder, StatusCode};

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
}
