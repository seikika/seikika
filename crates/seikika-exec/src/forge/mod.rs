//! Forges (docs/design/forges.md): where a portal's repositories live, and what Seikika asks of
//! them: open a review for a pushed branch, and say whose a token is. One [`ForgeDriver`] per
//! `forge::Kind`; the manifest side (`forges:`, resolving a URL to a forge) is
//! `seikika_model::forge`. CI is not a forge capability: `crate::ci` starts runs on the CI host
//! a forge's entry names, or on the forge's own CI.

pub mod github;
pub mod gitlab;

use crate::executor::git;
use reqwest::RequestBuilder;
use seikika_model::forge::{Kind, Resolved};
use serde_json::Value;
use std::path::Path;

/// A branch to push and propose for review.
pub struct Proposal<'a> {
    /// The repository the branch is pushed from.
    pub repo: &'a Path,
    pub remote: &'a str,
    pub branch: &'a str,
    /// The branch it would merge into.
    pub target: &'a str,
    pub title: &'a str,
    pub body: &'a str,
}

/// What Seikika asks of one forge type.
pub trait ForgeDriver: Sync {
    fn kind(&self) -> Kind;

    /// `req` with `token` in the header this forge reads it from.
    fn auth(&self, req: RequestBuilder, token: String) -> RequestBuilder;

    /// The username in this forge's `GET /user`, or why the account can't act.
    fn username(&self, user: &Value) -> Result<Option<String>, String>;

    /// Open a review for `head`, already pushed, on `f`'s project, with its token: `{forge, url,
    /// …}`, or `{forge, error}` when it can't (the branch stays pushed, and the run `proposed`).
    fn open_review(&self, f: &Resolved, head: &str, base: &str, title: &str, body: &str) -> Value;

    /// Push a proposed branch and open its review.
    fn propose(&self, f: &Resolved, p: &Proposal<'_>) -> Result<Value, String> {
        git(p.repo, &["push", "-q", p.remote, p.branch])?;
        Ok(self.open_review(f, p.branch, p.target, p.title, p.body))
    }
}

/// The driver for a forge type.
pub fn driver(kind: Kind) -> &'static dyn ForgeDriver {
    match kind {
        Kind::Github => &github::Github,
        Kind::Gitlab => &gitlab::Gitlab,
    }
}

/// Open a pull or merge request for `head`, already pushed, on `f`'s project, with its token.
pub fn open_review(f: &Resolved, head: &str, base: &str, title: &str, body: &str) -> Value {
    driver(f.kind).open_review(f, head, base, title, body)
}

/// Who an identity token belongs to, as the forge says, held against the forge's `users`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// The account's username.
    pub login: String,
    /// Whether `users` lists this login, with the account id the forge gave. A listed login
    /// with another id is refused outright; an unlisted one is `false`.
    pub listed: bool,
}

/// Who owns an approver's identity `token` on the forge `f` (`seikika run
/// --identity-token-file`). When `f.users` lists the token's login, the forge's account id must
/// be the one listed: a login a forge gave to another account after a rename or deletion is
/// refused.
pub fn identify(f: &seikika_model::manifest::Forge, token: &str) -> Result<Identity, String> {
    let (kind, api) = identity_api(f)?;
    let (login, id) = account(kind, &api, token)?;
    let Some((_, want)) = f
        .users
        .iter()
        .find(|(listed, _)| listed.eq_ignore_ascii_case(&login))
    else {
        return Ok(Identity {
            login,
            listed: false,
        });
    };
    match id {
        Some(id) if id == *want => Ok(Identity {
            login,
            listed: true,
        }),
        Some(id) => Err(format!(
            "{} says the token is {login}, account {id}, but this portal lists {login} as account \
             {want}: the login may have passed to someone else; check forges[].users",
            f.url
        )),
        None => Err(format!(
            "{} named no account id for {login}, so it cannot be held to forges[].users",
            f.url
        )),
    }
}

/// The API an identity token may go to: the forge's `api`, or its default, over HTTPS (HTTP only
/// to loopback), on the forge's own host or its `api.` subdomain (`api.github.com`). The
/// manifest is the checkout's, and a checkout of a repository the approver does not control
/// could otherwise name a server of its own and collect the token.
pub(crate) fn identity_api(f: &seikika_model::manifest::Forge) -> Result<(Kind, String), String> {
    let kind =
        seikika_model::forge::kind_of(f).ok_or_else(|| format!("forge {}: no type", f.url))?;
    let api = f
        .api
        .clone()
        .unwrap_or_else(|| seikika_model::forge::default_api(kind, &f.url));
    let parse = |u: &str| {
        reqwest::Url::parse(u)
            .ok()
            .filter(|u| u.host_str().is_some())
            .ok_or_else(|| format!("forge {}: {u} is not a URL", f.url))
    };
    let (forge, to) = (parse(&f.url)?, parse(&api)?);
    let loopback = to.host_str().is_some_and(|h| {
        let h = h.trim_start_matches('[').trim_end_matches(']');
        h == "localhost"
            || h.parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    });
    if to.scheme() != "https" && !(to.scheme() == "http" && loopback) {
        return Err(format!(
            "forge {}: an identity token goes only over HTTPS (or to loopback), and its API is {api}",
            f.url
        ));
    }
    let (host, at) = (forge.host_str().unwrap_or(""), to.host_str().unwrap_or(""));
    if at != host && at.strip_prefix("api.") != Some(host) {
        return Err(format!(
            "forge {}: its API {api} is not on the forge's host, so your identity token is not sent there; \
             check this checkout's forges[].api",
            f.url
        ));
    }
    Ok((kind, api))
}

/// Who owns `token` on a forge, as its username: GitLab's `GET /user` `username` (an active
/// account only), GitHub's `login`. The token goes to `api` and nowhere else.
pub fn whoami(kind: Kind, api: &str, token: &str) -> Result<String, String> {
    account(kind, api, token).map(|(login, _)| login)
}

/// Who owns `token` on a forge: its username and the numeric account `id` both GitHub's and
/// GitLab's `GET /user` give.
fn account(kind: Kind, api: &str, token: &str) -> Result<(String, Option<u64>), String> {
    let d = driver(kind);
    let url = format!("{}/user", api.trim_end_matches('/'));
    let (st, text) =
        crate::http::send(d.auth(crate::http::client().get(url), token.trim().to_owned()))?;
    if !st.is_success() {
        return Err(format!("{} did not accept the token ({st})", kind.name()));
    }
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let login = d
        .username(&v)?
        .ok_or_else(|| format!("{} named no user for the token", kind.name()))?;
    Ok((login, v["id"].as_u64()))
}
