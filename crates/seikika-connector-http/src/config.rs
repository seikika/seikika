//! `SEIKIKA_CONNECTOR_CONFIG`, checked and compiled before the connector registers.

use crate::template::Template;
use regex::Regex;
use seikika_connect::github_app::Installation;
use seikika_expr::Expr;
use serde::Deserialize;
use std::collections::BTreeMap;

/// Records read for one key, and of one full read, unless `limit` says otherwise.
const ASKED: usize = 20;
const LISTED: usize = 10_000;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    /// The product's name in messages.
    pub tool: String,
    pub url: String,
    pub auth: Option<Auth>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    pub ca: Option<String>,
    kinds: BTreeMap<String, KindConfig>,
}

/// How a request says who it is from. A secret that is not set leaves its key out.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Auth {
    /// The API needs none. Said outright, because `{}` is what a secret that is not set leaves.
    #[serde(default)]
    pub none: bool,
    pub bearer: Option<String>,
    /// What stands before the token, for an API that does not call it `Bearer `.
    pub scheme: Option<String>,
    pub basic: Option<Basic>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    pub github_app: Option<Installation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Basic {
    pub user: Option<String>,
    pub password: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct KindConfig {
    key: Option<String>,
    get: GetConfig,
    items: Option<String>,
    next: Option<NextConfig>,
    #[serde(default)]
    with: BTreeMap<String, GetConfig>,
    id: Option<String>,
    record: Option<String>,
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetConfig {
    path: String,
    #[serde(default)]
    query: BTreeMap<String, String>,
    /// What a slash in a `{{+ }}` value becomes in the path.
    #[serde(default = "slash")]
    slash: String,
    /// Answers that mean the tool has no such thing.
    #[serde(default = "not_found")]
    unknown: Vec<u16>,
}

fn slash() -> String {
    "/".into()
}

fn not_found() -> Vec<u16> {
    vec![404]
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NextConfig {
    #[serde(default)]
    link: bool,
    page: Option<PageConfig>,
    cursor: Option<CursorConfig>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PageConfig {
    query: String,
    #[serde(default = "one")]
    first: usize,
    #[serde(default = "one")]
    step: usize,
}

fn one() -> usize {
    1
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CursorConfig {
    query: String,
    value: String,
}

/// One record kind.
pub struct Kind {
    /// What a key looks like, for a kind that is read by key. A kind without it is read in full.
    pub key: Option<Regex>,
    pub get: Get,
    pub items: Option<Expr>,
    pub next: Next,
    pub with: Vec<(String, Get)>,
    pub id: Option<Expr>,
    pub record: Option<Expr>,
    pub limit: usize,
}

pub struct Get {
    pub path: Template,
    pub slash: String,
    pub query: Vec<(String, Template)>,
    pub unknown: Vec<u16>,
}

/// Where the next page of a list is.
pub enum Next {
    None,
    /// In the `Link` header, as `rel="next"`.
    Link,
    /// At the next number, until a page is empty.
    Page {
        query: String,
        first: usize,
        step: usize,
    },
    /// At the value an expression over `response` gives, until it gives none.
    Cursor {
        query: String,
        value: Expr,
    },
}

impl Config {
    pub fn kinds(&self) -> Result<BTreeMap<String, Kind>, String> {
        if self.kinds.is_empty() {
            return Err("kinds must name at least one record kind".into());
        }
        let compiled = self.kinds.iter().map(|(name, k)| {
            let kind = k.compile().map_err(|e| format!("kinds.{name}.{e}"))?;
            Ok((name.clone(), kind))
        });
        compiled.collect()
    }
}

/// An expression that reads a variable it does not get is refused now, not at each read.
pub fn cel(source: &str, reads: &[&str]) -> Result<Expr, String> {
    seikika_expr::check_variables(source, reads).map_err(|e| e.to_string())?;
    Expr::compile(source)
}

fn optional(at: &str, source: &Option<String>, reads: &[&str]) -> Result<Option<Expr>, String> {
    let expr = source.as_deref().map(|s| cel(s, reads)).transpose();
    expr.map_err(|e| format!("{at}: {e}"))
}

impl KindConfig {
    fn compile(&self) -> Result<Kind, String> {
        let asked = self.key.is_some();
        let key = self
            .key
            .as_deref()
            .map(|k| Regex::new(&format!("^(?:{k})$")));
        let key = key.transpose().map_err(|e| format!("key: {e}"))?;
        if !asked && self.id.is_none() {
            return Err("id: a kind without `key` is read in full, so its records need ids".into());
        }
        let base: &[&str] = if asked { &["key"] } else { &[] };
        let vars = |more: &[&'static str]| [base, more].concat();
        let with = self.with.iter().map(|(name, get)| {
            let get = get
                .compile(&vars(&["item"]))
                .map_err(|e| format!("with.{name}.{e}"))?;
            Ok::<_, String>((name.clone(), get))
        });
        let limit = self.limit.unwrap_or(if asked { ASKED } else { LISTED });
        Ok(Kind {
            key,
            get: self.get.compile(base).map_err(|e| format!("get.{e}"))?,
            items: optional("items", &self.items, &vars(&["response"]))?,
            next: self
                .next
                .as_ref()
                .map_or(Ok(Next::None), NextConfig::compile)?,
            with: with.collect::<Result<_, _>>()?,
            id: optional("id", &self.id, &vars(&["item", "with"]))?,
            record: optional("record", &self.record, &vars(&["item", "with"]))?,
            limit,
        })
    }
}

impl GetConfig {
    fn compile(&self, reads: &[&str]) -> Result<Get, String> {
        // An empty path reads `url` itself, for a tool that is one JSON file.
        let rooted = self.path.is_empty() || self.path.starts_with('/');
        if !rooted || self.path.contains(['?', '#']) {
            return Err("path: must be empty or start with /, and hold no query".into());
        }
        let query = self.query.iter().map(|(name, value)| {
            let value = Template::parse(value, reads).map_err(|e| format!("query.{name}: {e}"))?;
            Ok::<_, String>((name.clone(), value))
        });
        Ok(Get {
            path: Template::parse(&self.path, reads).map_err(|e| format!("path: {e}"))?,
            query: query.collect::<Result<_, _>>()?,
            slash: self.slash.clone(),
            unknown: self.unknown.clone(),
        })
    }
}

impl NextConfig {
    fn compile(&self) -> Result<Next, String> {
        match (self.link, &self.page, &self.cursor) {
            (true, None, None) => Ok(Next::Link),
            (false, Some(p), None) => Ok(Next::Page {
                query: p.query.clone(),
                first: p.first,
                step: p.step,
            }),
            (false, None, Some(c)) => {
                let value = cel(&c.value, &["response"]);
                Ok(Next::Cursor {
                    query: c.query.clone(),
                    value: value.map_err(|e| format!("next.cursor.value: {e}"))?,
                })
            }
            _ => Err("next: needs one of link: true, page and cursor".into()),
        }
    }
}
