//! Checks on `federation.reportSources`: how a parent reads each child's publication, who in the
//! parent may see it, and how fresh it must be (docs/design/federated-storage.md).

use crate::manifest::{ReportSource, parse_duration};

/// One problem with a report source: a diagnostic code, the field's JSON pointer and a message.
pub type Problem = (&'static str, String, String);

/// How a source is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// A file staged beside the manifest.
    Path,
    /// A file at a ref of a git repository.
    Git,
    /// A served portal's report view.
    Url,
    /// A command that prints the publication.
    Command,
}

impl Transport {
    /// The transport a source declares, or `None` when it declares none or several.
    pub fn of(source: &ReportSource) -> Option<Self> {
        let declared = [
            (source.url.is_some(), Self::Url),
            (source.git.is_some(), Self::Git),
            (!source.command.is_empty(), Self::Command),
        ];
        let mut chosen = declared.iter().filter(|(on, _)| *on).map(|(_, t)| *t);
        match (chosen.next(), chosen.next()) {
            (Some(Self::Url | Self::Command), None) if source.path.is_some() => None,
            (Some(Self::Git), None) if source.path.is_none() => None,
            (Some(t), None) => Some(t),
            (None, _) if source.path.is_some() => Some(Self::Path),
            _ => None,
        }
    }

    /// The name used in reports.
    pub fn name(self) -> &'static str {
        match self {
            Self::Path => "path",
            Self::Git => "git",
            Self::Url => "url",
            Self::Command => "command",
        }
    }
}

/// Who in the parent sees a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Audience {
    /// Everyone, including guests and offline reports.
    Public,
    /// Every signed-in caller.
    Members,
    /// The portal's admins.
    Admins,
    /// Members of one group, by the parent's own authorization model.
    Group(String),
}

impl Audience {
    /// The audience a source declares; `public: true` means `Public`, and the default is `Admins`.
    pub fn of(source: &ReportSource) -> Result<Self, String> {
        let declared = match source.audience.as_deref() {
            None => None,
            Some("public") => Some(Self::Public),
            Some("members") => Some(Self::Members),
            Some("admins") => Some(Self::Admins),
            Some(group) => match group.strip_prefix("group:") {
                Some(id) if !id.is_empty() && !id.contains(char::is_whitespace) => {
                    Some(Self::Group(id.to_owned()))
                }
                _ => {
                    return Err(format!(
                        "{group:?} is not an audience: use public, members, admins or group:<id>"
                    ));
                }
            },
        };
        match (declared, source.public) {
            (None, true) => Ok(Self::Public),
            (None, false) => Ok(Self::Admins),
            (Some(Self::Public), _) => Ok(Self::Public),
            (Some(_), true) => Err("public: true contradicts a narrower audience".into()),
            (Some(a), false) => Ok(a),
        }
    }
}

fn env_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_uppercase() || c == '_')
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// Whether a URL reaches this machine only, so a token sent over plain HTTP stays on it.
fn loopback(url: &str) -> bool {
    let rest = url.strip_prefix("http://").unwrap_or_default();
    let host = rest.split(['/', '?']).next().unwrap_or_default();
    let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
    let host = if host.starts_with('[') {
        host.split(']').next().map(|h| &h[1..]).unwrap_or_default()
    } else {
        host.split(':').next().unwrap_or_default()
    };
    matches!(host, "localhost" | "127.0.0.1" | "::1")
}

fn relative(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

/// Every problem with one source, as `(code, pointer, message)`.
pub fn check(key: &str, source: &ReportSource) -> Vec<Problem> {
    let at = |field: &str| {
        format!(
            "/federation/reportSources/{}/{field}",
            key.replace('/', "~1")
        )
    };
    let mut out: Vec<Problem> = Vec::new();
    if Transport::of(source).is_none() {
        out.push((
            "source.transport",
            at(""),
            "declare exactly one of path, git with path, url or command".into(),
        ));
    }
    if let Some(path) = &source.path
        && !relative(path)
    {
        out.push((
            "path",
            at("path"),
            "use a file path relative to the portal directory without . or ..".into(),
        ));
    }
    url_problems(source, &at, &mut out);
    git_problems(source, &at, &mut out);
    command_problems(source, &at, &mut out);
    digest_problems(source, &at, &mut out);
    timing_problems(source, &at, &mut out);
    if let Err(message) = Audience::of(source) {
        out.push(("source.audience", at("audience"), message));
    }
    out
}

fn git_problems(source: &ReportSource, at: &dyn Fn(&str) -> String, out: &mut Vec<Problem>) {
    if source.git_ref.is_some() && source.git.is_none() {
        out.push((
            "source.ref",
            at("ref"),
            "ref applies only to a git source".into(),
        ));
    }
    if let Some(r) = &source.git_ref
        && (r.starts_with('-') || r.is_empty() || r.contains(char::is_whitespace))
    {
        out.push(("source.ref", at("ref"), format!("{r:?} is not a git ref")));
    }
}

fn command_problems(source: &ReportSource, at: &dyn Fn(&str) -> String, out: &mut Vec<Problem>) {
    if source.command.first().is_some_and(String::is_empty) {
        out.push(("source.command", at("command/0"), "name a program".into()));
    }
    for (i, name) in source.env.iter().enumerate() {
        if !env_name(name) {
            out.push((
                "source.env",
                at(&format!("env/{i}")),
                format!("{name:?} is not an environment variable name"),
            ));
        } else if servers_own(name) {
            out.push((
                "source.env",
                at(&format!("env/{i}")),
                format!("{name} is one of the server's own credentials and settings; a command source may not be handed it. Give the command a variable of its own"),
            ));
        }
    }
    if !source.env.is_empty() && source.command.is_empty() {
        out.push((
            "source.env",
            at("env"),
            "env applies only to a command source".into(),
        ));
    }
}

fn digest_problems(source: &ReportSource, at: &dyn Fn(&str) -> String, out: &mut Vec<Problem>) {
    let Some(digest) = &source.digest else {
        return;
    };
    let hex = digest.strip_prefix("sha256:").unwrap_or_default();
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        out.push((
            "source.digest",
            at("digest"),
            "write sha256: and 64 hex digits".into(),
        ));
    }
    if source.url.is_some() {
        out.push((
            "source.digest",
            at("digest"),
            "a served portal's report changes with every snapshot; pin a staged, git or command source".into(),
        ));
    }
}

fn timing_problems(source: &ReportSource, at: &dyn Fn(&str) -> String, out: &mut Vec<Problem>) {
    for (field, value) in [
        ("maxStaleness", &source.max_staleness),
        ("refresh", &source.refresh),
    ] {
        if let Some(v) = value
            && parse_duration(v).is_none_or(|d| d.is_zero())
        {
            out.push((
                "source.duration",
                at(field),
                format!("{v:?} is not a duration: a whole number and s, m, h or d"),
            ));
        }
    }
}

/// Whether a variable holds one of the server's own secrets, which no source may be given
/// (threat model F3): Seikika's (`SEIKIKA_*`: personal access tokens, connector tokens, the
/// approval key), OpenFGA's (`OPENFGA_*`) and the database's (`DATABASE_URL`, and libpq's
/// `PGPASSWORD`, `PGHOST`, …).
pub fn servers_own(name: &str) -> bool {
    // libpq's variables are PG and a word (PGPASSWORD); PGP_KEY is someone else's.
    let libpq = name.len() > 2 && name.starts_with("PG") && !name.contains('_');
    libpq || name == "DATABASE_URL" || ["SEIKIKA_", "OPENFGA_"].iter().any(|p| name.starts_with(p))
}

/// Whether a variable may not be a source's `token`, which is sent as a bearer token to the
/// source's host: the server's own secrets, and the credentials the server and its connectors
/// hold for other services (`VAULT_*`, `AWS_*`, `AZURE_*`, `GOOGLE_*`, `CLOUDSDK_*`,
/// `GITHUB_TOKEN`, `GH_TOKEN`, `GITLAB_TOKEN`). A command source may still be given a cloud
/// profile to read a bucket with.
pub fn never_a_source_token(name: &str) -> bool {
    const PREFIXES: &[&str] = &["VAULT_", "AWS_", "AZURE_", "GOOGLE_", "CLOUDSDK_"];
    const NAMES: &[&str] = &["GITHUB_TOKEN", "GH_TOKEN", "GITLAB_TOKEN"];
    servers_own(name) || NAMES.contains(&name) || PREFIXES.iter().any(|p| name.starts_with(p))
}

fn url_problems(source: &ReportSource, at: &dyn Fn(&str) -> String, out: &mut Vec<Problem>) {
    if let Some(name) = &source.token {
        if !env_name(name) {
            out.push((
                "source.token",
                at("token"),
                format!("{name:?} is not an environment variable name; name the variable that holds the token"),
            ));
        }
        if source.url.is_none() {
            out.push((
                "source.token",
                at("token"),
                "token applies only to a url source".into(),
            ));
        }
        if env_name(name) && never_a_source_token(name) {
            out.push((
                "source.token",
                at("token"),
                format!("{name} is one of the server's own credentials and settings, and would be sent to the source's host; name a variable that holds only this source's read token"),
            ));
        }
    }
    let Some(url) = &source.url else { return };
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        out.push(("source.url", at("url"), "use an http or https URL".into()));
    } else if url.starts_with("http://") && !loopback(url) {
        out.push((
            "source.insecure",
            at("url"),
            "plain http would send the token and the child's data in the clear; use https, or a loopback address".into(),
        ));
    }
    let authority = url.split_once("://").map_or("", |(_, rest)| rest);
    if authority
        .split(['/', '?', '#'])
        .next()
        .is_some_and(|a| a.contains('@'))
    {
        out.push((
            "source.url",
            at("url"),
            "the URL carries credentials, which would reach the manifest and error messages; name the variable that holds them in token".into(),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(yaml: &str) -> ReportSource {
        serde_norway::from_str(&format!("title: t\n{yaml}")).unwrap()
    }

    fn codes(yaml: &str) -> Vec<&'static str> {
        check("k", &source(yaml))
            .into_iter()
            .map(|(c, _, _)| c)
            .collect()
    }

    #[test]
    fn each_transport_alone_is_accepted() {
        for yaml in [
            "path: a.json",
            "git: ../repo\npath: .seikika/report.json\nref: main",
            "url: https://payments.example\ntoken: PAYMENTS_TOKEN",
            "url: http://127.0.0.1:8080",
            "command: [python3, read.py]\nenv: [AWS_PROFILE]",
        ] {
            assert!(codes(yaml).is_empty(), "{yaml}: {:?}", codes(yaml));
        }
    }

    #[test]
    fn reports_use_stable_transport_names_and_parse_public_audiences() {
        for (yaml, transport, name) in [
            ("path: source.json", Transport::Path, "path"),
            (
                "git: public-reports\npath: source.json",
                Transport::Git,
                "git",
            ),
            ("url: https://reports.example", Transport::Url, "url"),
            ("command: [read-report]", Transport::Command, "command"),
        ] {
            assert_eq!(Transport::of(&source(yaml)), Some(transport));
            assert_eq!(transport.name(), name);
        }
        for yaml in [
            "path: reports.json\npublic: true",
            "path: reports.json\naudience: public",
            "path: reports.json\npublic: true\naudience: public",
        ] {
            assert_eq!(Audience::of(&source(yaml)), Ok(Audience::Public));
        }
    }

    #[test]
    fn source_options_are_tied_to_their_transport_and_report_the_right_path() {
        let invalid_source = source("path: ../source.json\nref: main\nenv: [REPORT_TOKEN]");
        let problems = check("org/backend", &invalid_source);
        let labels = problems
            .iter()
            .map(|(code, path, _)| (*code, path.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(
            labels,
            [
                ("path", "/federation/reportSources/org~1backend/path"),
                ("source.ref", "/federation/reportSources/org~1backend/ref"),
                ("source.env", "/federation/reportSources/org~1backend/env"),
            ]
        );

        let digest = format!("sha256:{}", "0".repeat(64));
        assert_eq!(
            codes(&format!("url: https://reports.example\ndigest: {digest}")),
            ["source.digest"]
        );
        assert!(codes(&format!("path: reports.json\ndigest: {digest}")).is_empty());
        assert_eq!(
            codes("command: ['']\nenv: [invalid-name]"),
            ["source.command", "source.env"]
        );
        assert_eq!(codes("url: ftp://reports.example"), ["source.url"]);
    }

    #[test]
    fn mixed_or_missing_transports_are_refused() {
        for yaml in [
            "public: true",
            "url: https://x\ncommand: [a]",
            "git: ../r",
            "url: https://x\npath: a.json",
        ] {
            assert!(codes(yaml).contains(&"source.transport"), "{yaml}");
        }
    }

    #[test]
    fn a_source_may_not_name_the_servers_own_credentials() {
        for name in [
            "SEIKIKA_PATS",
            "SEIKIKA_APPROVAL_KEY",
            "DATABASE_URL",
            "PGPASSWORD",
            "OPENFGA_DATASTORE_URI",
        ] {
            assert_eq!(
                codes(&format!("url: https://x\ntoken: {name}")),
                ["source.token"],
                "{name}"
            );
            assert_eq!(
                codes(&format!("command: [x]\nenv: [{name}]")),
                ["source.env"],
                "{name}"
            );
        }
        assert!(codes("url: https://x\ntoken: PAYMENTS_READ_TOKEN").is_empty());
        assert!(codes("command: [x]\nenv: [BUCKET_TOKEN]").is_empty());
        assert!(codes("url: https://x\ntoken: PGP_KEY").is_empty());
        // Credentials the server holds for other services are never a source's bearer token, though
        // a command may be given a cloud profile to read a bucket with.
        for name in [
            "VAULT_TOKEN",
            "AWS_SECRET_ACCESS_KEY",
            "GITHUB_TOKEN",
            "GOOGLE_ACCESS_TOKEN",
        ] {
            assert_eq!(
                codes(&format!("url: https://x\ntoken: {name}")),
                ["source.token"],
                "{name}"
            );
        }
        assert!(codes("command: [x]\nenv: [AWS_PROFILE]").is_empty());
    }

    #[test]
    fn a_token_over_plain_http_to_another_host_is_refused() {
        assert_eq!(
            codes("url: http://payments.internal:8080\ntoken: T"),
            ["source.insecure"]
        );
        assert!(codes("url: http://[::1]:9/\ntoken: T").is_empty());
        assert_eq!(
            codes("url: http://evil@127.0.0.1.example\ntoken: T"),
            ["source.insecure", "source.url"]
        );
    }

    #[test]
    fn credentials_in_the_url_are_refused() {
        assert_eq!(
            codes("url: https://reader:s3cret@payments.example"),
            ["source.url"]
        );
        assert!(codes("url: https://payments.example/v1/views/report?by=a@b").is_empty());
    }

    #[test]
    fn audiences_durations_digests_and_names_are_checked() {
        assert_eq!(codes("path: a\naudience: everyone"), ["source.audience"]);
        assert_eq!(
            codes("path: a\npublic: true\naudience: group:x"),
            ["source.audience"]
        );
        assert_eq!(codes("path: a\nmaxStaleness: 1w"), ["source.duration"]);
        assert_eq!(codes("path: a\nrefresh: 0s"), ["source.duration"]);
        assert_eq!(codes("path: a\ndigest: md5:00"), ["source.digest"]);
        assert_eq!(codes("url: https://x\ntoken: my-token"), ["source.token"]);
        assert_eq!(codes("path: a\ntoken: T"), ["source.token"]);
        assert_eq!(
            codes("git: r\npath: a\nref: --upload-pack=x"),
            ["source.ref"]
        );
        assert_eq!(
            Audience::of(&source("path: a\naudience: group:leads")),
            Ok(Audience::Group("leads".into()))
        );
        assert_eq!(Audience::of(&source("path: a")), Ok(Audience::Admins));
    }
}
