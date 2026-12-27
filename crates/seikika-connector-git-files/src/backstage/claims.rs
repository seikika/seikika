//! Which declarations of an entity can be trusted while a repository cannot be read in full.
//!
//! A file that cannot be read may declare any name. What it held before is known when the connector
//! has followed the portal from its first record on, and then only names in dispute have to wait. On
//! a portal without records nobody holds anything yet, so what can be read is used. A repository
//! that could not be read on that first look keeps its say: if it turns out to declare an entity
//! too, neither side gets it. Without that history, every new claim waits.

use super::Known;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What is known of who may declare what, besides who holds it.
#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Claims {
    /// Whether every holder is known: the portal had no records at the start, or every file could
    /// be read once.
    sure: bool,
    /// The repositories never read in full since a first look that could not.
    doubted: BTreeSet<String>,
    /// Entities that several repositories declared and none held, with those repositories.
    disputed: BTreeMap<String, BTreeSet<String>>,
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
    /// others could not say so on the first look, and then it is in dispute.
    pub fn holder(
        &mut self,
        name: &str,
        declarers: BTreeSet<String>,
        known: &Known,
    ) -> Option<String> {
        let holder = known.get(name).filter(|holder| {
            let mut others = declarers.iter().filter(|repo| repo != holder);
            declarers.contains(*holder) && !others.any(|repo| self.doubted.contains(repo))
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

    /// Whether several repositories declared `name`, and none held it.
    pub fn is_disputed(&self, name: &str) -> bool {
        self.disputed.contains_key(name)
    }

    /// Learn from a look that found the holders in `known`, and could not read some repositories
    /// in full. `is_first` says that nothing was read before it.
    pub fn looked(&mut self, known: &Known, unread: &BTreeSet<&str>, is_first: bool) {
        if unread.is_empty() {
            self.sure = true;
        }
        if is_first && self.sure {
            self.doubted = unread.iter().map(|repo| (*repo).to_owned()).collect();
        }
        self.doubted.retain(|repo| unread.contains(repo.as_str()));
        self.disputed.retain(|name, _| !known.contains_key(name));
    }
}
