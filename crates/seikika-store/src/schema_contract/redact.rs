//! Connection strings in error messages: a store's errors reach logs and, through a parent,
//! public reports, so its user names and passwords are replaced first.

/// Percent-decode a URL component; a malformed escape stays as it is.
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match (
            b[i],
            b.get(i + 1).and_then(|c| hex(*c)),
            b.get(i + 2).and_then(|c| hex(*c)),
        ) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (c, _, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The user names and passwords a connection string carries: in its authority, and as libpq's
/// `user` and `password` query parameters; each as written and percent-decoded.
fn credentials(url: &str) -> (Vec<String>, Vec<String>) {
    let (mut users, mut passwords) = (Vec::new(), Vec::new());
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let (before_query, query) = rest.split_once('?').unwrap_or((rest, ""));
    let authority = before_query.split('/').next().unwrap_or("");
    if let Some((info, _)) = authority.rsplit_once('@') {
        let (u, p) = info.split_once(':').unwrap_or((info, ""));
        users.push(u.to_owned());
        passwords.push(p.to_owned());
    }
    for pair in query.split('&') {
        match pair.split_once('=') {
            Some(("user", v)) => users.push(v.to_owned()),
            Some(("password", v)) => passwords.push(v.to_owned()),
            _ => {}
        }
    }
    let both = |v: Vec<String>| {
        let mut all: Vec<String> = v.iter().flat_map(|s| [s.clone(), decode(s)]).collect();
        all.retain(|s| !s.is_empty());
        // Longest first, so a secret that contains another is replaced whole.
        all.sort_by_key(|s| std::cmp::Reverse(s.len()));
        all.dedup();
        all
    };
    (both(users), both(passwords))
}

/// Replace `word` where it stands as a whole word, so a short user name such as `dx` does not
/// mask `index`.
fn replace_word(text: &str, word: &str) -> String {
    let inside = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(word) {
        let (head, tail) = rest.split_at(at);
        out.push_str(head);
        let bounded =
            !inside(out.chars().next_back()) && !inside(tail[word.len()..].chars().next());
        out.push_str(if bounded { "***" } else { word });
        rest = &tail[word.len()..];
    }
    out.push_str(rest);
    out
}

/// Keep the connection string's passwords and user names out of an error message: a password
/// wherever it appears, a user name where it stands as a word.
pub fn redact(message: &str, url: &str) -> String {
    let (users, passwords) = credentials(url);
    let mut out = message.to_owned();
    for p in &passwords {
        out = out.replace(p.as_str(), "***");
    }
    for u in &users {
        out = replace_word(&out, u);
    }
    out
}

#[cfg(test)]
mod redact_tests {
    #[test]
    fn redacts_the_user_and_password() {
        let url = "postgres://dx:s3cr3t@db.example/x";
        assert_eq!(
            super::redact(
                "password authentication failed for user \"dx\" with s3cr3t",
                url
            ),
            "password authentication failed for user \"***\" with ***"
        );
        assert_eq!(
            super::redact("no password", "postgres://db/x"),
            "no password"
        );
    }

    #[test]
    fn redacts_decoded_names_and_query_credentials_but_not_parts_of_words() {
        let url = "postgres://us%40er:p%2Fw@db/x?user=other&password=hunter22";
        assert_eq!(
            super::redact("role \"us@er\" p/w us%40er p%2Fw", url),
            "role \"***\" *** *** ***"
        );
        assert_eq!(
            super::redact("user \"other\" said hunter22", url),
            "user \"***\" said ***"
        );
        // sqlx and libpq end the user information at the last `@`, so a password may hold one
        // unencoded: it is redacted whole, not from its first `@`.
        assert_eq!(
            super::redact(
                "user \"dx\" with p@ss@w0rd failed",
                "postgres://dx:p@ss@w0rd@db.example/x"
            ),
            "user \"***\" with *** failed"
        );
        // A short user name is replaced only where it stands alone.
        assert_eq!(
            super::redact("role \"dx\" has no index", "postgres://dx:pw@db/x"),
            "role \"***\" has no index"
        );
    }
}
