//! A file's whole answer: what it is, what owns it and what checks it, from policy alone.

use crate::classify::{Classification, classify};
use crate::profile::{self, Check, Excluded, Policy, Standard};
use crate::units::{self, Unit};
use crate::{attributes, read_head};
use seikika_model::languages::{Languages, language_id};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// One unit that owns the file.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Owner {
    pub id: String,
    pub ecosystem: String,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The portal entity it is, from `languages.units.attach`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
}

/// How far the portal's policy reaches a file.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Its language has a profile.
    Profiled,
    /// An exclusion says no profile governs it.
    Excluded,
    /// Generated or vendored, and no dialect names it: nobody edits it by hand.
    Ignored,
    /// Its language has no profile: no policy says what checks it.
    Unprofiled,
    /// Linguist can't tell its language from the candidates.
    Ambiguous,
    /// No language: binary, or a name Linguist doesn't know.
    Unknown,
}

/// The answer for one path.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Resolution {
    pub path: String,
    pub exists: bool,
    #[serde(flatten)]
    pub class: Classification,
    /// `language:<slug>`, when the language is settled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    pub status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excluded: Option<Excluded>,
    pub dialects: Vec<String>,
    /// Innermost first.
    pub units: Vec<Owner>,
    pub checks: Vec<Check>,
    pub standards: Vec<Standard>,
    pub checklists: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skill: Option<String>,
}

/// The checkout and its policy, loaded once for many paths.
pub struct Resolver {
    pub root: PathBuf,
    pub policy: Policy,
    attrs: attributes::Files,
    /// Every unit, or `None` to find the units for each path from its ancestors alone.
    units: Option<Vec<Unit>>,
}

fn check_root(root: &Path) -> Result<(), String> {
    if root.is_dir() {
        Ok(())
    } else {
        Err(format!(
            "language checkout root {} must be an existing directory; check languages.root",
            root.display()
        ))
    }
}

impl Resolver {
    /// A resolver that finds units per path, reading only the manifests above it: the fastest
    /// start for a few paths, such as preflight's one.
    pub fn new(root: &Path, cfg: Languages) -> Result<Self, String> {
        check_root(root)?;
        Ok(Resolver {
            root: root.to_path_buf(),
            policy: Policy::new(cfg)?,
            attrs: attributes::Files::for_root(root),
            units: None,
        })
    }

    /// A resolver with every unit of the checkout found up front from `files`, for resolving the
    /// whole checkout.
    pub fn with_files(root: &Path, cfg: Languages, files: &[String]) -> Result<Self, String> {
        check_root(root)?;
        let units = units::discover(root, files, &cfg.units)?;
        Ok(Resolver {
            root: root.to_path_buf(),
            policy: Policy::new(cfg)?,
            attrs: attributes::Files::from_list(root, files),
            units: Some(units),
        })
    }

    /// What `.gitattributes` says about `path`.
    pub(crate) fn attrs_for(&self, path: &str) -> crate::classify::Attributes {
        self.attrs.for_path(path)
    }

    /// The units the resolver found, when it found them up front.
    pub fn units(&self) -> Option<&[Unit]> {
        self.units.as_deref()
    }

    /// Resolve one checkout-relative path, which need not exist.
    pub fn resolve(&self, path: &str) -> Result<Resolution, String> {
        let full = self.root.join(path);
        let exists = full.is_file();
        let head = if exists { read_head(&full) } else { None };
        let class = classify(
            &self.policy,
            path,
            head.as_deref(),
            &self.attrs.for_path(path),
        );
        let owned;
        let all = match &self.units {
            Some(all) => all.as_slice(),
            None => {
                owned = units::discover_for(&self.root, path, &self.policy.cfg.units)?;
                owned.as_slice()
            }
        };
        Ok(self.answer(path, exists, class, all))
    }

    pub(crate) fn answer(
        &self,
        path: &str,
        exists: bool,
        class: Classification,
        all: &[Unit],
    ) -> Resolution {
        let p = &self.policy;
        let language = class.language.clone();
        let profile = language.as_deref().and_then(|l| p.profile(l));
        let dialects = language
            .as_deref()
            .map(|l| p.dialects(l, path))
            .unwrap_or_default();
        let excluded = p.excluded(path);
        let units: Vec<Owner> = units::owners(path, all)
            .into_iter()
            .map(|u| Owner {
                id: u.id(),
                ecosystem: u.ecosystem.clone(),
                path: u.path.clone(),
                name: u.name.clone(),
                subject: u.subject(&p.cfg.units),
            })
            .collect();
        // Linguist's own `vendored` paths take in `.github/` and `.vscode/`, which portals
        // maintain, so only `.gitattributes` vendors a file out of policy
        // (D01M9CRSW2S96VQCG91H9CDSGZN, "Rejected").
        let vendored = self.attrs_for(path).vendored == Some(true);
        let status = if excluded.is_some() {
            Status::Excluded
        } else if (class.generated || vendored) && dialects.is_empty() {
            // A dialect that names the file is explicit policy, even for a lockfile.
            Status::Ignored
        } else if profile.is_some() {
            Status::Profiled
        } else if !class.candidates.is_empty() {
            Status::Ambiguous
        } else if language.is_some() {
            Status::Unprofiled
        } else {
            Status::Unknown
        };
        // everyFile tools reach every file their own `skip` leaves, whatever its status.
        let every = p.every_file(path);
        let (checks, standards, checklists, skill) = if status == Status::Profiled {
            (
                profile::checks(profile, &dialects, &every),
                profile::standards(profile, &dialects),
                profile::checklists(profile, &dialects),
                profile::skill(profile, &dialects),
            )
        } else {
            (
                profile::checks(None, &[], &every),
                Vec::new(),
                Vec::new(),
                None,
            )
        };
        Resolution {
            path: path.to_owned(),
            exists,
            id: language.as_deref().map(language_id),
            kind: language
                .as_deref()
                .and_then(|l| crate::adapter::kind(l, &p.cfg)),
            class,
            status,
            excluded,
            dialects: dialects.iter().map(|(n, _)| (*n).to_owned()).collect(),
            units,
            checks,
            standards,
            checklists,
            skill,
        }
    }
}
