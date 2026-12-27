//! Which declarations of an entity can be trusted while a repository cannot be read in full.
//!
//! A file that cannot be read may declare any name. What it held before is known when the connector
//! has followed the portal from its first record on, and then only names in dispute have to wait. A
//! new name is used, though a file that cannot be read may declare it too. The repository of that
//! file keeps its say on that name: if it turns out to declare it, neither side gets it. What
//! somebody held before the file broke stays theirs. Without that history, every new claim waits.

use super::Known;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What is known of who may declare what, besides who holds it.
#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Claims {
    /// Whether every holder is known: the portal had no records at the start, or every file could
    /// be read once.
    sure: bool,
    /// Names that somebody got while some repositories could not be read, by those of them that
    /// could not be read since either.
    doubted: Vec<Doubt>,
    /// Entities that several repositories declared and none held, with those repositories.
    disputed: BTreeMap<String, BTreeSet<String>>,
}

/// Repositories that may turn out to declare names which others hold.
#[derive(Clone, Deserialize, Serialize)]
struct Doubt {
    repos: BTreeSet<String>,
    names: BTreeSet<String>,
}

impl Claims {
    /// Those of a portal that has no records of this connector.
    pub fn of_a_new_portal() -> Self {
        Claims {
            sure: true,
            ..Claims::default()
        }
    }

    /// Whether every holder is known.
    pub fn is_sure(&self) -> bool {
        self.sure
    }

    /// Who holds `name` among the repositories that declare it now. Nobody does when one of the
    /// others could not be read since that one got it, and then it is in dispute.
    pub fn holder(
        &mut self,
        name: &str,
        declarers: BTreeSet<String>,
        known: &Known,
    ) -> Option<String> {
        let holder = known.get(name).filter(|holder| {
            let mut others = declarers.iter().filter(|repo| repo != holder);
            declarers.contains(*holder) && !others.any(|repo| self.is_doubted(name, repo))
        });
        if holder.is_none() {
            let disputed = self.disputed.entry(name.to_owned());
            disputed.or_default().extend(declarers);
        }
        holder.cloned()
    }

    /// Whether `repo` may be the first to hold `name` while others are `unread`.
    pub fn may_claim(&self, name: &str, repo: &str, unread: &BTreeSet<&str>) -> bool {
        let mut others = unread.iter().filter(|other| **other != repo);
        match self.disputed.get(name) {
            _ if !self.sure => others.next().is_none(),
            Some(declarers) => !others.any(|other| declarers.contains(*other)),
            None => true,
        }
    }

    /// Whether `repo` could not be read since somebody else got `name`.
    fn is_doubted(&self, name: &str, repo: &str) -> bool {
        let mut doubts = self.doubted.iter();
        doubts.any(|doubt| doubt.repos.contains(repo) && doubt.names.contains(name))
    }

    /// Whether several repositories declared `name`, and none held it.
    pub fn is_disputed(&self, name: &str) -> bool {
        self.disputed.contains_key(name)
    }

    /// Learn from a look that found the holders in `known`, where those `before` it were known, and
    /// that could not read some repositories in full.
    pub fn looked(&mut self, before: &Known, known: &Known, unread: &BTreeSet<&str>) {
        if unread.is_empty() {
            self.sure = true;
        }
        self.disputed.retain(|name, _| !known.contains_key(name));
        let new = known.keys().filter(|name| !before.contains_key(*name));
        self.doubted.push(Doubt {
            repos: unread.iter().map(|repo| (*repo).to_owned()).collect(),
            names: new.cloned().collect(),
        });
        // Many looks can end with the same repositories, so each set of them is kept once.
        let mut doubted: BTreeMap<BTreeSet<String>, BTreeSet<String>> = BTreeMap::new();
        for mut doubt in std::mem::take(&mut self.doubted) {
            doubt.repos.retain(|repo| unread.contains(repo.as_str()));
            doubt.names.retain(|name| known.contains_key(name));
            if !doubt.repos.is_empty() && !doubt.names.is_empty() {
                doubted.entry(doubt.repos).or_default().extend(doubt.names);
            }
        }
        let doubted = doubted.into_iter();
        self.doubted = doubted
            .map(|(repos, names)| Doubt { repos, names })
            .collect();
    }
}
